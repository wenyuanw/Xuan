//! Camera-space interpolation and display rendering for the ILCE-6700.
//! Detail comes exclusively from the mosaic. A small embedded preview, if
//! present, supplies one scalar exposure estimate (no pixel blending).
use super::{BLACK, HEIGHT, Mosaic, STRIDE, WIDTH};
use crate::decode::Frame;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    thread,
};

// D65 XYZ -> camera for this model, composed with linear sRGB -> XYZ,
// normalized to neutral after white balance, then inverted.
const TO_RGB: [[f32; 3]; 3] = [
    [1.570834, -0.394614, -0.176220],
    [-0.171331, 1.631567, -0.460236],
    [-0.018051, -0.414460, 1.432511],
];
const SCALE: i32 = 4096;
const TONE: [(f32, f32); 14] = [
    (0., 0.),
    (0.03, 6.),
    (0.08, 16.),
    (0.17, 32.),
    (0.375, 64.),
    (0.65, 96.),
    (1., 128.),
    (1.55, 160.),
    (2.45, 192.),
    (4.6, 224.),
    (7.5, 240.),
    (11.5, 248.),
    (18., 253.),
    (27., 255.),
];

fn curve(x: f32, inverse: bool) -> f32 {
    let (mut a, mut b) = (0., 0.);
    for &(u, v) in &TONE[1..] {
        let (c, d) = if inverse { (v, u) } else { (u, v) };
        if x <= c {
            return b + (d - b) * ((x - a) / (c - a));
        }
        (a, b) = (c, d);
    }
    b
}

struct Display {
    clip: [i32; 3],
    matrix: [[i32; 3]; 3],
    tone: Vec<u8>,
}
impl Display {
    fn new(raw: &Mosaic, reference: Option<&Frame>) -> Self {
        let matrix = TO_RGB.map(|row| {
            std::array::from_fn(|i| (row[i] * raw.gains[i] * SCALE as f32).round() as i32)
        });
        let mid = reference.and_then(|f| raw.middle_gray(f)).unwrap_or(2100.);
        // Clip in white-balanced camera space. Applying gains to an already
        // saturated white site without a shared ceiling creates magenta casts.
        let white = (super::WHITE - BLACK) as f32;
        let clip = raw.gains.map(|g| (white / g).round() as i32);
        let end = 255. - curve(white / mid, false);
        let tone = (0..=super::WHITE - BLACK)
            .map(|x| {
                let x = x as f32;
                let shoulder = (x / white).powi(2);
                (curve(x / mid, false) + end * shoulder).round() as u8
            })
            .collect();
        Self { clip, matrix, tone }
    }

    #[inline(always)]
    fn pixel(&self, r: i32, g: i32, b: i32) -> [u8; 4] {
        let r = (r - BLACK as i32).clamp(0, self.clip[0]);
        let g = (g - BLACK as i32).clamp(0, self.clip[1]);
        let b = (b - BLACK as i32).clamp(0, self.clip[2]);
        let channel = |[x, y, z]: [i32; 3]| {
            let value = (r * x + g * y + b * z + SCALE / 2) >> 12;
            self.tone[value.clamp(0, (super::WHITE - BLACK) as i32) as usize]
        };
        [
            channel(self.matrix[2]),
            channel(self.matrix[1]),
            channel(self.matrix[0]),
            255,
        ]
    }
}

#[derive(Default)]
struct Line {
    green: Vec<i32>,
    diff: Vec<i32>,
}
impl Line {
    fn new() -> Self {
        Self {
            green: vec![0; WIDTH],
            diff: vec![0; WIDTH + 2],
        }
    }
}

impl Mosaic {
    fn middle_gray(&self, reference: &Frame) -> Option<f32> {
        let w = reference.width as usize;
        let h = reference.height as usize;
        if w < 120 || h < 80 || !(1.45..=1.55).contains(&(w as f32 / h as f32)) {
            return None;
        }
        let mut samples = Vec::new();
        for y in (3..h - 3).step_by(3) {
            let sy = (20 + (2 * y + 1) * 4128 / (2 * h)) & !1;
            for x in (3..w - 3).step_by(3) {
                let g = reference.pixels[4 * (y * w + x) + 1];
                if !(45..=195).contains(&g) {
                    continue;
                }
                let sx = (26 + (2 * x + 1) * 6192 / (2 * w)) & !1;
                let i = sy * STRIDE + sx;
                let raw = |j: usize| self.samples[i + j] as f32 - BLACK as f32;
                let linear = raw(0) * self.gains[0] * TO_RGB[1][0]
                    + (raw(1) + raw(STRIDE)) * 0.5 * TO_RGB[1][1]
                    + raw(STRIDE + 1) * self.gains[2] * TO_RGB[1][2];
                if linear > 0. {
                    samples.push(linear / curve(g as f32, true));
                }
            }
        }
        if samples.len() < 64 {
            return None;
        }
        let n = samples.len() / 2;
        let (_, median, _) = samples.select_nth_unstable_by(n, f32::total_cmp);
        Some(median.clamp(520., 4800.))
    }

    #[inline]
    fn row(&self, y: isize) -> &[u16] {
        // Reflect across the last sensor site, preserving Bayer parity.
        let y = y.unsigned_abs();
        let y = if y >= HEIGHT { 2 * (HEIGHT - 1) - y } else { y };
        &self.samples[y * STRIDE..y * STRIDE + WIDTH]
    }

    // Estimate missing green in the lower-gradient direction. The second
    // difference of the measured color keeps sharp detail at red/blue sites.
    fn green_line(&self, y: isize, dst: &mut Line) {
        let [above2, above, row, below, below2] = [-2, -1, 0, 1, 2].map(|d| self.row(y + d));
        for x in 0..WIDTH {
            let site = row[x] as i32;
            let green = if (x ^ (y as usize)) & 1 != 0 {
                site
            } else {
                let l = row[x.abs_diff(1)] as i32;
                let r = row[if x == WIDTH - 1 { WIDTH - 2 } else { x + 1 }] as i32;
                let t = above[x] as i32;
                let b = below[x] as i32;
                let far = if x >= WIDTH - 2 {
                    2 * WIDTH - 4 - x
                } else {
                    x + 2
                };
                let dh = 2 * site - row[x.abs_diff(2)] as i32 - row[far] as i32;
                let dv = 2 * site - above2[x] as i32 - below2[x] as i32;
                let hgrad = (l - r).abs() + dh.abs();
                let vgrad = (t - b).abs() + dv.abs();
                let h = 2 * (l + r) + dh;
                let v = 2 * (t + b) + dv;
                let g = if hgrad + 24 < vgrad {
                    (h + 2) >> 2
                } else if vgrad + 24 < hgrad {
                    (v + 2) >> 2
                } else {
                    (h + v + 4) >> 3
                };
                g.clamp(l.min(r).min(t).min(b), l.max(r).max(t).max(b))
            };
            dst.green[x] = green;
            dst.diff[x + 1] = site - green;
        }
        dst.diff[0] = dst.diff[2];
        dst.diff[WIDTH + 1] = dst.diff[WIDTH - 1];
    }

    fn rows(&self, display: &Display, start: usize, out: &mut [u8], cancel: &AtomicBool) {
        let (mut prev, mut curr, mut next) = (Line::new(), Line::new(), Line::new());
        self.green_line(start as isize - 1, &mut prev);
        self.green_line(start as isize, &mut curr);
        for (dy, row) in out
            .as_chunks_mut::<{ WIDTH * 4 }>()
            .0
            .iter_mut()
            .enumerate()
        {
            if dy % 16 == 0 && cancel.load(Ordering::Relaxed) {
                return;
            }
            let y = start + dy;
            self.green_line(y as isize + 1, &mut next);
            let even = y & 1 == 0;
            for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let g = curr.green[x];
                let (h, v) = if (x & 1 == 0) == even {
                    let diagonal =
                        prev.diff[x] + prev.diff[x + 2] + next.diff[x] + next.diff[x + 2];
                    (curr.diff[x + 1], (diagonal + 2) >> 2)
                } else {
                    (
                        (curr.diff[x] + curr.diff[x + 2] + 1) >> 1,
                        (prev.diff[x + 1] + next.diff[x + 1] + 1) >> 1,
                    )
                };
                let (r, b) = if even { (g + h, g + v) } else { (g + v, g + h) };
                *pixel = display.pixel(r, g, b);
            }
            std::mem::swap(&mut prev, &mut curr);
            std::mem::swap(&mut curr, &mut next);
        }
    }

    pub(super) fn render(&self, reference: Option<&Frame>, cancel: &AtomicBool) -> Option<Vec<u8>> {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let display = Display::new(self, reference);
        let mut pixels = vec![0; WIDTH * HEIGHT * 4];
        let lanes =
            thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(1).clamp(1, 6));
        let chunk = HEIGHT.div_ceil(lanes);
        thread::scope(|scope| {
            let d = &display;
            for (i, block) in pixels.chunks_mut(chunk * WIDTH * 4).enumerate() {
                if (i + 1) * chunk >= HEIGHT {
                    self.rows(d, chunk * i, block, cancel);
                } else {
                    scope.spawn(move || self.rows(d, chunk * i, block, cancel));
                }
            }
        });
        (!cancel.load(Ordering::Relaxed)).then_some(pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancelled_sensor_never_samples_or_returns_a_partial_frame() {
        let mosaic = Mosaic {
            samples: vec![],
            gains: [1.; 3],
        };
        assert!(mosaic.render(None, &AtomicBool::new(true)).is_none());
    }
    #[test]
    fn saturated_neutral_remains_white_after_white_balance() {
        let mosaic = Mosaic {
            samples: vec![],
            gains: [2.8, 1., 1.52],
        };
        let display = Display::new(&mosaic, None);
        assert_eq!(display.pixel(16383, 16383, 16383), [255; 4]);
        assert_eq!(display.pixel(512, 512, 512), [0, 0, 0, 255]);
    }
    #[test]
    fn tone_is_monotone_and_invertible() {
        let mut previous = 0.;
        for i in 0..=255 {
            let linear = curve(i as f32, true);
            assert!(linear >= previous);
            assert!((curve(linear, false) - i as f32).abs() < 0.001);
            previous = linear;
        }
    }
}
