//! Local, orientation-aware comparison of rendered previews. These are cues
//! for review, never a source of automatic file operations or review marks.
use crate::decode::Frame;
use std::hash::{DefaultHasher, Hasher};

pub(super) struct Signature {
    hash: u64,
    exact: u64,
    aspect: f32,
    grid: [u8; 256],
    chroma: [i16; 32],
    mean: i32,
    spread: u32,
}

impl Signature {
    /// Locality-sensitive hash buckets limit unrelated comparisons on large
    /// volumes. An identical rendered preview always uses the same buckets.
    pub fn bands(&self) -> impl Iterator<Item = (usize, u8)> + '_ {
        self.hash.to_le_bytes().into_iter().enumerate()
    }
    pub fn matches(&self, other: &Self) -> bool {
        if self.exact == other.exact {
            return true;
        }
        if (self.aspect / other.aspect - 1.).abs() > 0.06
            || self.spread.min(other.spread) < 7
            || self.mean.abs_diff(other.mean) > 32
            || (self.hash ^ other.hash).count_ones() > 16
        {
            return false;
        }
        let tint: u32 = self
            .chroma
            .iter()
            .zip(other.chroma)
            .map(|(a, b)| u32::from(a.abs_diff(b)))
            .sum();
        if tint > 32 * 15 {
            return false;
        }
        let offset = self.mean - other.mean;
        let mut residual = 0_u32;
        let mut outliers = 0;
        for (&a, b) in self.grid.iter().zip(other.grid) {
            let d = (i32::from(a) - i32::from(b) - offset).unsigned_abs();
            residual += d;
            outliers += u32::from(d > 36);
        }
        residual <= 256 * 12 && outliers < 24
    }
    pub fn digest(&self) -> u64 {
        self.exact
    }
}

/// Return an upright copy only when needed. Face crops and perceptual
/// signatures must agree for camera-rotated and physically rotated JPEGs.
pub(super) fn upright(frame: &mut Frame) {
    let (w, h) = (frame.width as usize, frame.height as usize);
    let o = frame.info.orientation;
    if !(2..=8).contains(&o) {
        return;
    }
    let (dw, dh) = if o >= 5 { (h, w) } else { (w, h) };
    let mut data = vec![0; w * h * 4];
    for y in 0..dh {
        for x in 0..dw {
            let (sx, sy) = match o {
                2 => (w - x - 1, y),
                3 => (w - x - 1, h - y - 1),
                4 => (x, h - y - 1),
                5 => (y, x),
                6 => (y, h - x - 1),
                7 => (w - y - 1, h - x - 1),
                _ => (w - y - 1, x),
            };
            let q = (sx + sy * w) * 4;
            let p = (x + y * dw) * 4;
            data[p..p + 4].copy_from_slice(&frame.pixels[q..q + 4]);
        }
    }
    frame.width = dw as u32;
    frame.height = dh as u32;
    frame.pixels = data;
    frame.info.orientation = 1;
}

pub(super) fn measure(f: &Frame) -> (super::Quality, Signature) {
    let (w, h) = (f.width as usize, f.height as usize);
    let n = (w * h) as u32;
    let mut gray = Vec::with_capacity(n as usize);
    let mut hist = [0_u32; 64];
    let mut total = 0_u64;
    let mut grid = [0_u32; 256];
    let mut bin = [0_u32; 256];
    let mut chroma = [0_i64; 32];
    let mut counts = [0_i64; 16];
    let mut lows = 0;
    let mut highs = 0;
    let xs: Vec<_> = (0..w).map(|x| x * 16 / w).collect();
    for (y, row) in f.pixels.chunks_exact(w * 4).enumerate() {
        let v = y * 16 / h;
        for (&u, &[b, g, r, _]) in xs.iter().zip(row.as_chunks::<4>().0) {
            let y = ((u32::from(r) * 54 + u32::from(g) * 183 + u32::from(b) * 19 + 128) >> 8) as u8;
            gray.push(y);
            lows += u32::from(y <= 6);
            highs += u32::from(y >= 249);
            total += u64::from(y);
            hist[y as usize / 4] += 1;
            let at = v * 16 + u;
            grid[at] += u32::from(y);
            bin[at] += 1;
            let at = v / 4 * 4 + u / 4;
            chroma[at * 2] += i64::from(r) - i64::from(g);
            chroma[at * 2 + 1] += i64::from(b) - i64::from(g);
            counts[at] += 1;
        }
    }
    let peak = hist.iter().copied().max().unwrap_or(1).max(1);
    let mean = (total / u64::from(n.max(1))) as i32;
    let quality = super::Quality {
        sharpness: acutance(&gray, w, h),
        portrait: Default::default(),
        brightness: mean as u8,
        shadows: (lows * 1000 / n.max(1)) as u16,
        highlights: (highs * 1000 / n.max(1)) as u16,
        histogram: hist.map(|x| ((x as f32 / peak as f32).sqrt() * 255.) as u8),
    };
    let grid: [u8; 256] = std::array::from_fn(|i| (grid[i] / bin[i].max(1)) as u8);
    let chroma = std::array::from_fn(|i| (chroma[i] / counts[i / 2].max(1)) as i16);
    let spread = grid
        .iter()
        .map(|&v| i32::from(v).abs_diff(mean))
        .sum::<u32>()
        / 256;
    let mut hash = 0;
    for y in 0..8 {
        for x in 0..8 {
            let at = y * 32 + x * 2;
            let left = u16::from(grid[at]) + u16::from(grid[at + 16]);
            let right = u16::from(grid[at + 1]) + u16::from(grid[at + 17]);
            hash = (hash << 1) | u64::from(right > left + 3);
        }
    }
    let mut digest = DefaultHasher::new();
    digest.write_usize(w);
    digest.write_usize(h);
    digest.write(&f.pixels);
    (
        quality,
        Signature {
            hash,
            exact: digest.finish(),
            aspect: w as f32 / h as f32,
            grid,
            chroma,
            mean,
            spread,
        },
    )
}

// Estimate edge width at local maxima, comparing a 2-pixel transition with
// its 6-pixel neighbourhood. Reject weak/flat regions, then use the upper
// quartile of textured tiles to avoid penalizing a sharp subject with bokeh.
fn acutance(g: &[u8], w: usize, h: usize) -> Option<u8> {
    if w.min(h) < 64 || w.max(h) < 200 {
        return None;
    }
    let mut sum = [0_u64; 48];
    let mut weights = [0_u64; 48];
    for y in (4..h - 4).step_by(2) {
        for x in (4..w - 4).step_by(2) {
            let p = y * w + x;
            let tile = (y * 6 / h) * 8 + x * 8 / w;
            for (d, cross) in [(1, w), (w, 1)] {
                let sample = |i: usize| {
                    i32::from(g[i]) * 2 + i32::from(g[i - cross]) + i32::from(g[i + cross])
                };
                let a = sample(p - d);
                let b = sample(p + d);
                if a.abs_diff(b) < 28 {
                    continue;
                }
                let center = sample(p);
                let l = sample(p - 2 * d);
                let r = sample(p + 2 * d);
                let near = a
                    .abs_diff(b)
                    .max(center.abs_diff(l))
                    .max(center.abs_diff(r));
                let far = sample(p - 3 * d).abs_diff(sample(p + 3 * d));
                if far < 88 || near > far * 2 {
                    continue;
                }
                let weight = u64::from(far.min(512));
                weights[tile] += weight;
                sum[tile] += weight * u64::from(near.min(far)) * 1000 / u64::from(far);
            }
        }
    }
    let mut tiles: Vec<_> = (0..48)
        .filter(|&i| weights[i] >= 1950)
        .map(|i| sum[i] / weights[i])
        .collect();
    if tiles.len() < 3 {
        return None;
    }
    tiles.sort_unstable();
    let q = tiles[tiles.len() * 3 / 4];
    Some(((q.saturating_sub(345) * 100 / 600).min(100)) as u8)
}
