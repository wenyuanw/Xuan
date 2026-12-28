//! Bounded TIFF/EXIF reader. Reads only the index, never sensor strips.
//! An α6700 places a thumbnail in IFD1, a screen preview in IFD0 and a
//! full-resolution JPEG in IFD2. DNG previews can instead be a single strip.
mod camera;
use crate::catalog::{Asset, Kind};
use std::{
    collections::HashSet,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
};

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Info {
    pub camera: String,
    pub lens: String,
    pub date: String,
    pub millis: Option<u16>,
    pub focal: String,
    pub aperture: String,
    pub shutter: String,
    pub iso: String,
    pub width: u32,
    pub height: u32,
    pub orientation: u16,
    pub adobe_rgb: bool,
}

impl Info {
    pub fn oriented(&self) -> (u32, u32) {
        if (5..=8).contains(&self.orientation) {
            (self.height, self.width)
        } else {
            (self.width, self.height)
        }
    }

    pub fn exposure(&self) -> String {
        [&self.focal, &self.aperture, &self.shutter, &self.iso]
            .into_iter()
            .map(String::as_str)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("    ")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preview {
    pub offset: u64,
    pub len: usize,
    pub width: u32,
    pub height: u32,
    pub thumbnail: bool,
}

#[derive(Debug, Default)]
pub struct Index {
    pub info: Info,
    pub previews: Vec<Preview>,
}

const MAX_PREVIEW: usize = 80 * 1024 * 1024;

impl Index {
    pub fn read(file: &mut File, asset: &Asset, buf: &mut Vec<u8>) -> io::Result<Self> {
        Self::read_preview(file, asset, buf, false)
    }

    pub(crate) fn read_preview(
        file: &mut File,
        asset: &Asset,
        buf: &mut Vec<u8>,
        grid: bool,
    ) -> io::Result<Self> {
        let size = match asset.kind {
            // Fetch the typical ARW screen preview in one contiguous buffered
            // read. Splitting header and tail across concurrent tiles causes
            // extra seeks on a spindle. Larger previews still read the tail.
            Kind::Arw if grid => 768 * 1024,
            Kind::Arw => 208 * 1024,
            Kind::Dng => 1024 * 1024,
            // Z-series Nikon sub-IFDs can follow a 270 KiB RGB thumbnail.
            Kind::Camera
                if asset
                    .path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("nef")) =>
            {
                512 * 1024
            }
            Kind::Camera => 256 * 1024,
            Kind::Jpeg => 208 * 1024,
            Kind::Other => 64 * 1024,
        };
        buf.resize(size.min(asset.len as usize), 0);
        file.read_exact(buf)?;
        let mut index = Self::parse(buf, asset.len);
        if matches!(asset.kind, Kind::Camera | Kind::Dng) {
            camera::refine(&mut index, buf, file, asset.len);
            if file.stream_position()? != buf.len() as u64 {
                file.seek(SeekFrom::Start(buf.len() as u64))?;
            }
        }
        Ok(index)
    }

    pub fn parse(data: &[u8], file_len: u64) -> Self {
        if let Some(index) = camera::container(data, file_len) {
            return index;
        }
        let jpeg = data.starts_with(b"\xff\xd8");
        let mut idx = Self::default();
        let (base, dimensions) = if jpeg {
            jpeg_header(data, file_len, &mut idx)
        } else {
            (Some(0), None)
        };
        if let Some(base) = base
            && let Some(tif) = Tiff::new(&data[base..], base as u64, file_len)
            && let Some(start) = tif.u32(4)
        {
            let mut visited = HashSet::new();
            tif.walk(start, Node::Main, 0, &mut visited, &mut idx);
        }
        if let Some((w, h)) = dimensions {
            idx.info.width = w;
            idx.info.height = h;
        }
        idx.previews.sort_by_key(|p| (!p.thumbnail, p.len));
        idx.previews.dedup_by_key(|p| (p.offset, p.len));
        idx
    }

    pub fn pick(&self, large: bool) -> Option<Preview> {
        if large {
            self.previews
                .iter()
                .max_by_key(|p| {
                    let pixels = p.width as u64 * p.height as u64;
                    (!p.thumbnail, pixels.max(p.len as u64))
                })
                .copied()
        } else {
            self.previews
                .iter()
                .find(|p| !p.thumbnail && (p.width == 0 || p.width >= 640))
                .or_else(|| self.previews.last())
                .copied()
        }
    }
}

impl Preview {
    pub fn bytes<'a>(
        &self,
        file: &mut File,
        head: &'a [u8],
        body: &'a mut Vec<u8>,
    ) -> io::Result<&'a [u8]> {
        let start = self.offset as usize;
        if let Some(data) = head.get(start..start + self.len) {
            return Ok(data);
        }
        body.resize(self.len, 0);
        let copied = head.len().saturating_sub(start).min(self.len);
        if copied != 0 {
            body[..copied].copy_from_slice(&head[start..start + copied]);
        }
        if start + copied != head.len() {
            file.seek(SeekFrom::Start(self.offset + copied as u64))?;
        }
        file.read_exact(&mut body[copied..])?;
        Ok(body)
    }
}

type JpegHeader = (Option<usize>, Option<(u32, u32)>);

fn jpeg_header(data: &[u8], file_len: u64, idx: &mut Index) -> JpegHeader {
    let mut pos = 2;
    let mut base = None;
    let mut dimensions = None;
    while pos + 4 <= data.len() && data[pos] == 0xff {
        while data.get(pos) == Some(&0xff) {
            pos += 1;
        }
        let Some(&id) = data.get(pos) else { break };
        if matches!(id, 0xda | 0xd9) {
            break;
        }
        pos += 1;
        if pos + 2 > data.len() {
            break;
        }
        let len = u16::from_be_bytes([data[pos], data[pos + 1]]) as usize;
        if len < 2 || pos + len > data.len() {
            break;
        }
        let body = &data[pos + 2..pos + len];
        if id == 0xe1 && body.starts_with(b"Exif\0\0") {
            base = Some(pos + 8);
        }
        if id == 0xe2
            && body.starts_with(b"MPF\0")
            && let Some(tif) = Tiff::new(&body[4..], (pos + 6) as u64, file_len)
            && let Some(preview) = tif.mp_preview()
        {
            idx.previews.push(preview);
        }
        if matches!(id, 0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf) && body.len() >= 5 {
            let h = u16::from_be_bytes([body[1], body[2]]);
            let w = u16::from_be_bytes([body[3], body[4]]);
            dimensions = Some((w as u32, h as u32));
        }
        pos += len;
    }
    (base, dimensions)
}

#[derive(Clone, Copy, PartialEq)]
enum Node {
    Main,
    Thumb,
    Other,
    Exif,
    Interop,
}

struct Tiff<'a> {
    data: &'a [u8],
    base: u64,
    file_len: u64,
    le: bool,
}

impl<'a> Tiff<'a> {
    fn new(data: &'a [u8], base: u64, file_len: u64) -> Option<Self> {
        let le = match data.get(..4)? {
            b"II*\0" | b"IIRO" | b"IIRS" | b"IIU\0" => true,
            b"MM\0*" | b"MMOR" => false,
            _ => return None,
        };
        Some(Self {
            data,
            base,
            file_len,
            le,
        })
    }

    fn u16(&self, i: usize) -> Option<u16> {
        let v = self.data.get(i..i + 2)?.try_into().ok()?;
        Some(if self.le {
            u16::from_le_bytes(v)
        } else {
            u16::from_be_bytes(v)
        })
    }

    fn u32(&self, i: usize) -> Option<u32> {
        let v = self.data.get(i..i + 4)?.try_into().ok()?;
        Some(if self.le {
            u32::from_le_bytes(v)
        } else {
            u32::from_be_bytes(v)
        })
    }

    fn field(&self, ifd: usize, tag: u16) -> Option<(u16, usize, usize)> {
        let n = self.u16(ifd)? as usize;
        if n > 2048 {
            return None;
        }
        for i in 0..n {
            let p = ifd + 2 + i * 12;
            if self.u16(p)? != tag {
                continue;
            }
            let kind = self.u16(p + 2)?;
            let count = self.u32(p + 4)? as usize;
            let unit = match kind {
                1 | 7 => 1,
                3 | 8 => 2,
                4 => 4,
                _ => return None,
            };
            let bytes = count.checked_mul(unit)?;
            let start = if bytes <= 4 {
                p + 8
            } else {
                self.u32(p + 8)? as usize
            };
            self.data.get(start..start.checked_add(bytes)?)?;
            return Some((kind, count, start));
        }
        None
    }

    // CIPA DC-007 MP Index. Only accept a Full HD large thumbnail. Other
    // pictures (depth, gain maps, stereo views, etc.) are not substitutes.
    fn mp_preview(&self) -> Option<Preview> {
        let ifd = self.u32(4)? as usize;
        let (7, n, start) = self.field(ifd, 0xb002)? else {
            return None;
        };
        if n % 16 != 0 || !(32..=4096).contains(&n) {
            return None;
        }
        for pos in (start + 16..start + n).step_by(16) {
            if self.u32(pos)? & 0x0fff_ffff != 0x010002 {
                continue;
            }
            let len = self.u32(pos + 4)? as usize;
            let offset = self.base + self.u32(pos + 8)? as u64;
            if (16..=MAX_PREVIEW).contains(&len)
                && offset >= self.base + self.data.len() as u64
                && offset + len as u64 <= self.file_len
            {
                return Some(Preview {
                    offset,
                    len,
                    width: 0,
                    height: 0,
                    thumbnail: false,
                });
            }
        }
        None
    }

    fn walk(
        &self,
        offset: u32,
        node: Node,
        depth: usize,
        seen: &mut HashSet<u32>,
        index: &mut Index,
    ) {
        if offset == 0 || depth > 8 || seen.len() >= 32 || !seen.insert(offset) {
            return;
        }
        let off = offset as usize;
        let Some(n) = self.u16(off).map(usize::from) else {
            return;
        };
        let end = off + 2 + n * 12;
        if n > 2048 || end > self.data.len() {
            return;
        }

        let mut next = Vec::new();
        let (mut offset_jpeg, mut len_jpeg) = (0, 0);
        let (mut strip, mut bytes, mut compression, mut photo) = (0, 0, 0, 0);
        let (mut width, mut height) = (0, 0);
        let info = &mut index.info;
        for pos in (off + 2..end).step_by(12) {
            // The complete IFD was bounds checked above, out-of-line values
            // are checked separately so a large MakerNote can simply be skipped.
            let key = self.u16(pos).unwrap();
            let t = self.u16(pos + 2).unwrap();
            let count = self.u32(pos + 4).unwrap() as usize;
            let unit = match t {
                1 | 2 | 6 | 7 => 1,
                3 | 8 => 2,
                4 | 9 | 11 | 13 => 4,
                5 | 10 | 12 => 8,
                _ => continue,
            };
            if key == 46 && t == 7 && node == Node::Main && self.data.starts_with(b"IIU\0") {
                offset_jpeg = self.u32(pos + 8).unwrap();
                len_jpeg = count as u32;
                continue;
            }
            if count == 0 || count > 4096 {
                continue;
            }
            let len = count * unit;
            let start = if len <= 4 {
                pos + 8
            } else {
                self.u32(pos + 8).unwrap() as usize
            };
            let Some(data) = self.data.get(start..start + len) else {
                continue;
            };
            let v = match unit {
                1 => data[0] as u32,
                2 => self.u16(start).unwrap() as u32,
                _ => self.u32(start).unwrap(),
            };
            let string = || {
                String::from_utf8_lossy(&data[..len.min(256)])
                    .trim_matches(|c: char| c.is_control() || c.is_whitespace())
                    .to_owned()
            };
            let ratio = || {
                if t != 5 {
                    return None;
                }
                let den = self.u32(start + 4)?;
                if den == 0 || v == 0 {
                    return None;
                }
                Some(v as f64 / den as f64)
            };
            match key {
                1 if node == Node::Interop => info.adobe_rgb |= data.starts_with(b"R03"),
                256 => width = v,
                257 => height = v,
                259 => compression = v,
                262 => photo = v,
                272 if node == Node::Main => info.camera = string(),
                273 if count == 1 => strip = v,
                274 if node == Node::Main && (1..=8).contains(&v) => info.orientation = v as u16,
                279 if count == 1 => bytes = v,
                306 if node == Node::Main && info.date.is_empty() => info.date = string(),
                330 if unit == 4 => {
                    for i in 0..count.min(16) {
                        if let Some(sub) = self.u32(start + i * 4) {
                            next.push((sub, Node::Other));
                        }
                    }
                }
                513 => offset_jpeg = v,
                514 => len_jpeg = v,
                34665 => next.push((v, Node::Exif)),
                33434 => {
                    if let Some(s) = ratio() {
                        info.shutter = if s < 0.5 {
                            format!("1/{:.0} s", 1.0 / s)
                        } else {
                            format!("{} s", decimal(s))
                        }
                    }
                }
                33437 => {
                    if let Some(f) = ratio() {
                        info.aperture = format!("ƒ/{}", decimal(f));
                    }
                }
                34855 if v > 0 => info.iso = format!("ISO {v}"),
                36867 => info.date = string(),
                37521 => {
                    let s = string();
                    let s = s.trim();
                    if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) {
                        info.millis = Some(
                            s.bytes()
                                .chain(std::iter::repeat(b'0'))
                                .take(3)
                                .fold(0u16, |a, b| a * 10 + u16::from(b - b'0')),
                        );
                    }
                }
                37386 => {
                    if let Some(mm) = ratio() {
                        info.focal = format!("{} mm", decimal(mm));
                    }
                }
                40961 => info.adobe_rgb |= v == 2,
                40962 => info.width = v,
                40963 => info.height = v,
                40965 => next.push((v, Node::Interop)),
                42036 => info.lens = string(),
                _ => {}
            }
        }
        if (node == Node::Main && info.width == 0)
            || (photo == 32803 && width.max(height) > info.width.max(info.height))
        {
            info.width = width;
            info.height = height;
        }
        if offset_jpeg == 0 && matches!(compression, 6 | 7) && matches!(photo, 2 | 6) {
            offset_jpeg = strip;
            len_jpeg = bytes;
        }
        let start = self.base + offset_jpeg as u64;
        if offset_jpeg > 0
            && (16..=MAX_PREVIEW).contains(&(len_jpeg as usize))
            && start + len_jpeg as u64 <= self.file_len
            && self
                .data
                .get(offset_jpeg as usize..offset_jpeg as usize + 2)
                .is_none_or(|sig| sig == b"\xff\xd8")
        {
            let thumbnail = node == Node::Thumb || (width != 0 && width < 480);
            index.previews.push(Preview {
                offset: start,
                len: len_jpeg as usize,
                width,
                height,
                thumbnail,
            });
            if !thumbnail && width > 0 && height > 0 && (info.width < 480 || info.height < 320) {
                info.width = width;
                info.height = height;
            }
        }
        if let Some(next_ifd) = self.u32(end)
            && next_ifd != 0
        {
            next.push((
                next_ifd,
                if node == Node::Main {
                    Node::Thumb
                } else {
                    Node::Other
                },
            ));
        }
        for (sub, kind) in next {
            self.walk(sub, kind, depth + 1, seen, index);
        }
    }
}

/// Access the numeric fields needed by the optional sensor path only.
/// Browsing and thumbnail generation never parse the tile arrays.
pub(crate) struct SensorIfd<'a> {
    tiff: Tiff<'a>,
    ifd: usize,
}

impl<'a> SensorIfd<'a> {
    pub fn read(data: &'a [u8]) -> Option<Self> {
        let tiff = Tiff::new(data, 0, data.len() as u64)?;
        let (4, 1, sub) = tiff.field(tiff.u32(4)? as usize, 0x014a)? else {
            return None;
        };
        let ifd = tiff.u32(sub)? as usize;
        Some(Self { tiff, ifd })
    }

    pub fn values<const N: usize>(&self, tag: u16) -> Option<[u32; N]> {
        let (kind, count, start) = self.tiff.field(self.ifd, tag)?;
        if count != N {
            return None;
        }
        let mut out = [0; N];
        for (i, v) in out.iter_mut().enumerate() {
            *v = match kind {
                1 => self.tiff.data[start + i] as u32,
                3 => self.tiff.u16(start + 2 * i)? as u32,
                8 => u32::try_from(self.tiff.u16(start + 2 * i)? as i16).ok()?,
                4 => self.tiff.u32(start + 4 * i)?,
                _ => return None,
            };
        }
        Some(out)
    }
}

fn decimal(x: f64) -> String {
    format!("{x:.1}").trim_end_matches(".0").to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_big_endian_and_ignores_cycles() {
        let mut data =
            b"MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\x08".to_vec();
        assert_eq!(Index::parse(&data, 26).info.orientation, 6);
        data[18] = 0xff;
        assert_eq!(Index::parse(&data, 26).info.orientation, 0);
        for i in 0..data.len() {
            Index::parse(&data[..i], u64::MAX);
        }
    }
    #[test]
    fn mpf_only_accepts_full_hd_preview_inside_the_file() {
        let mut jpeg = b"\xff\xd8\xff\xe2\0\x40MPF\0II*\0\x08\0\0\0".to_vec();
        jpeg.extend_from_slice(&[1, 0, 2, 0xb0, 7, 0, 32, 0, 0, 0, 26, 0, 0, 0, 0, 0, 0, 0]);
        jpeg.extend_from_slice(&[0; 16]); // first MP entry is the original
        let pos = jpeg.len();
        jpeg.extend_from_slice(&[2, 0, 1, 0x40, 32, 0, 0, 0, 120, 0, 0, 0, 0, 0, 0, 0]);
        let photo = Index::parse(&jpeg, 162).pick(false).unwrap();
        assert_eq!((photo.offset, photo.len, photo.thumbnail), (130, 32, false));
        for n in 0..jpeg.len() {
            assert!(Index::parse(&jpeg[..n], 162).pick(false).is_none());
        }
        assert!(Index::parse(&jpeg, 161).pick(false).is_none());
        jpeg[pos] = 3;
        assert!(Index::parse(&jpeg, 162).pick(false).is_none());
    }
    #[test]
    fn suspicious_offsets_and_truncation_are_safe() {
        for b in [0u8, 1, 0xff, 0x10, 0xcc] {
            for prefix in [
                b"II*\0".as_slice(),
                b"MM\0*",
                b"\xff\xd8\xff\xe1",
                b"\xff\xd8",
            ] {
                let mut data = prefix.to_vec();
                data.resize(300, b);
                for n in 0..data.len() {
                    Index::parse(&data[..n], 300);
                }
            }
        }
    }
}
