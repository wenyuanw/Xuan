//! A deliberately narrow decoder for Sony ILCE-6700 lossless-compressed
//! full-size ARWs. Never infer a layout from the file extension. A missing
//! field, unsupported JPEG variant or damaged tile falls back to WIC.
mod lossless;
mod render;
use crate::{
    decode::{Frame, Source},
    metadata::{Info, SensorIfd},
};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    sync::atomic::{AtomicBool, Ordering},
    thread,
};

const TILE: usize = 512;
const COLS: usize = 13;
const ROWS: usize = 9;
const TILES: usize = COLS * ROWS;
const STRIDE: usize = COLS * TILE;
const WIDTH: usize = 6240;
const HEIGHT: usize = 4168;
const BLACK: u16 = 512;
const WHITE: u16 = 16383;

struct Layout {
    start: u64,
    len: usize,
    tiles: [(usize, usize); TILES],
    gains: [f32; 3],
}

impl Layout {
    fn parse(header: &[u8], file_len: u64) -> Option<Self> {
        let ifd = SensorIfd::read(header)?;
        if ifd.values(0x100)? != [STRIDE as u32]
            || ifd.values(0x101)? != [(ROWS * TILE) as u32]
            || ifd.values(0x102)? != [14]
            || ifd.values(0x103)? != [7]
            || ifd.values(0x106)? != [32803]
            || ifd.values(0x115)? != [1]
            || ifd.values(0x142)? != [TILE as u32]
            || ifd.values(0x143)? != [TILE as u32]
            || ifd.values(0x828d)? != [2, 2]
            || ifd.values(0x828e)? != [0, 1, 1, 2]
            || ifd.values(0x7038)? != [6244, 4168]
            || ifd.values(0x7310)? != [BLACK as u32; 4]
            || ifd.values(0xc61d)? != [WHITE as u32]
            || ifd.values(0xc61f)? != [26, 20]
            || ifd.values(0xc620)? != [6192, 4128]
        {
            return None;
        }
        let [r, g1, g2, b] = ifd.values(0x7313)?;
        if g1 != g2 || ![r, g1, b].iter().all(|v| (128..=8192).contains(v)) {
            return None;
        }
        let gains = [r as f32 / g1 as f32, 1., b as f32 / g1 as f32];
        if !gains.iter().all(|g| (0.5..=6.).contains(g)) {
            return None;
        }
        let offsets = ifd.values::<TILES>(0x144)?;
        let sizes = ifd.values::<TILES>(0x145)?;
        let start = *offsets.iter().min()? as usize;
        let mut tiles = [(0, 0); TILES];
        for ((lo, hi), (offset, n)) in tiles.iter_mut().zip(offsets.into_iter().zip(sizes)) {
            if !(80..=1024 * 1024).contains(&n) {
                return None;
            }
            *lo = offset as usize - start;
            *hi = lo.checked_add(n as usize)?;
        }
        // The physical order can differ from the image order. Bound the
        // whole read, including any gaps. Do not seek once per tile on HDDs.
        let mut sorted = tiles;
        sorted.sort_unstable();
        let len = sorted.last()?.1;
        if len > 64 * 1024 * 1024
            || start as u64 + len as u64 > file_len
            || sorted.windows(2).any(|w| w[0].1 > w[1].0)
        {
            return None;
        }
        Some(Self {
            start: start as u64,
            len,
            tiles,
            gains,
        })
    }

    fn unpack(&self, file: &mut File, cancel: &AtomicBool) -> Option<Mosaic> {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let mut payload = vec![0; self.len];
        file.seek(SeekFrom::Start(self.start)).ok()?;
        // Keep the disk queue available for a new preview. No interruption
        // of foreign I/O handles or asynchronous buffers is necessary.
        for part in payload.chunks_mut(1024 * 1024) {
            file.read_exact(part).ok()?;
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
        }
        let mut samples = vec![0u16; STRIDE * TILE * ROWS];
        let lanes =
            thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(1).clamp(1, 5));
        let per = ROWS.div_ceil(lanes);
        let bytes = &payload;
        thread::scope(|scope| {
            let mut jobs = Vec::new();
            for (i, block) in samples.chunks_mut(per * STRIDE * TILE).enumerate() {
                let mut job = move || {
                    let mut scratch = Vec::with_capacity(400 * 1024);
                    for (row, rows) in block
                        .as_chunks_mut::<{ STRIDE * TILE }>()
                        .0
                        .iter_mut()
                        .enumerate()
                    {
                        for c in 0..COLS {
                            if cancel.load(Ordering::Relaxed) {
                                return None;
                            }
                            let (lo, hi) = self.tiles[(i * per + row) * COLS + c];
                            lossless::unpack(&bytes[lo..hi], &mut scratch, rows, c * TILE)?;
                        }
                    }
                    Some(())
                };
                if (i + 1) * per >= ROWS {
                    job()?;
                } else {
                    jobs.push(scope.spawn(job));
                }
            }
            for job in jobs {
                job.join().ok()??;
            }
            Some(())
        })?;
        Some(Mosaic {
            samples,
            gains: self.gains,
        })
    }
}

struct Mosaic {
    samples: Vec<u16>,
    gains: [f32; 3],
}

pub(crate) fn decode(
    file: &mut File,
    header: &[u8],
    len: u64,
    mut info: Info,
    reference: Option<&Frame>,
    cancel: &AtomicBool,
) -> Option<Frame> {
    if info.camera != "ILCE-6700" {
        return None;
    }
    let raw = Layout::parse(header, len)?.unpack(file, cancel)?;
    let pixels = raw.render(reference, cancel)?;
    info.width = WIDTH as u32;
    info.height = HEIGHT as u32;
    info.adobe_rgb = false;
    Some(Frame {
        pixels,
        width: info.width,
        height: info.height,
        preview_size: (info.width, info.height),
        info,
        source: Source::Sensor,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "local validation against an independent 6240x4168 LE u16 reference"]
    fn reference_mosaic() {
        let mut file = File::open(std::env::var_os("XUAN_REFERENCE_ARW").unwrap()).unwrap();
        let mut header = vec![0; 208 * 1024];
        file.read_exact(&mut header).unwrap();
        let layout =
            Layout::parse(&header, file.metadata().unwrap().len()).expect("unsupported layout");
        let t = std::time::Instant::now();
        let raw = layout
            .unpack(&mut file, &AtomicBool::new(false))
            .expect("invalid sensor stream");
        println!(
            "sensor {:.2} ms {:?}",
            t.elapsed().as_secs_f64() * 1000.,
            raw.gains
        );
        let mut reference = File::open(std::env::var_os("XUAN_REFERENCE_U16").unwrap()).unwrap();
        assert_eq!(
            reference.metadata().unwrap().len(),
            (WIDTH * HEIGHT * 2) as u64
        );
        let mut buf = vec![0; WIDTH * 2];
        for y in 0..HEIGHT {
            reference.read_exact(&mut buf).unwrap();
            for (x, p) in buf.as_chunks::<2>().0.iter().enumerate() {
                assert_eq!(
                    u16::from_le_bytes(*p),
                    raw.samples[y * STRIDE + x],
                    "pixel {x} {y}"
                );
            }
        }
    }
}
