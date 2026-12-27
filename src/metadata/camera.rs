//! Camera previews outside the conventional TIFF IFDs. Bound the search to
//! headers, advertised ranges and a small prefix of a maker-note JPEG. Do not
//! send lossless SOF3 Bayer data to the display JPEG codec.
use super::*;
use memchr::memmem;

fn be32(data: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_be_bytes(data.get(i..i + 4)?.try_into().ok()?))
}
fn valid(offset: u64, len: usize, limit: u64) -> bool {
    (16..=MAX_PREVIEW).contains(&len) && offset.checked_add(len as u64).is_some_and(|v| v <= limit)
}
fn push(index: &mut Index, offset: u64, len: usize, limit: u64, thumbnail: bool) {
    if valid(offset, len, limit) {
        index.previews.push(Preview {
            offset,
            len,
            width: 0,
            height: 0,
            thumbnail,
        });
    }
}

pub(super) fn container(data: &[u8], total: u64) -> Option<Index> {
    if data.starts_with(b"FUJIFILMCCD-RAW ") {
        let start = be32(data, 84)? as usize;
        let len = be32(data, 88)? as usize;
        if start < 92 || !valid(start as u64, len, total) {
            return None;
        }
        let mut index = Index::default();
        if let Some(bytes) = data.get(start..)
            && bytes.starts_with(b"\xff\xd8")
        {
            index.info = Index::parse(bytes, len as u64).info;
        }
        push(&mut index, start as u64, len, total, false);
        return Some(index);
    }
    if data.get(4..12)? != b"ftypcrx " {
        return None;
    }
    let mut result = Index::default();
    // Canon CR3 stores its primary and photographic metadata in distinct
    // embedded TIFF blocks. Offsets are relative to each block.
    for (name, node) in [(b"CMT1", Node::Main), (b"CMT2", Node::Exif)] {
        if let Some(start) = memmem::find(data, name)
            && start >= 4
            && let Some(size) = be32(data, start - 4)
            && size >= 16
            && (start - 4) as u64 + size as u64 <= total
            && let Some(slice) = data.get(start + 4..(start - 4 + size as usize).min(data.len()))
            && let Some(tiff) = Tiff::new(slice, (start + 4) as u64, total)
            && let Some(ptr) = tiff.u32(4)
        {
            tiff.walk(ptr, node, 0, &mut HashSet::new(), &mut result);
        }
    }
    for (name, n, thumb) in [(b"THMB", 12, true), (b"PRVW", 16, false)] {
        for k in memmem::find_iter(data, name).take(4) {
            if k < 4 {
                continue;
            }
            if let (Some(size), Some(len)) = (be32(data, k - 4), be32(data, k + n))
                && size >= 24
                && len <= size - 24
                && (k - 4) as u64 + size as u64 <= total
            {
                push(&mut result, (k + 20) as u64, len as usize, total, thumb);
            }
        }
    }
    // Single-sample JPEG tracks use an stsz size and an absolute chunk
    // offset. Inspect only matching sample tables and validate actual SOF.
    for k in memmem::find_iter(data, b"stbl").take(12) {
        if k < 4 {
            continue;
        }
        let Some(size) = be32(data, k - 4) else {
            continue;
        };
        if !(8..=262144).contains(&size) {
            continue;
        }
        let Some(table) = data.get(k + 4..k - 4 + size as usize) else {
            continue;
        };
        let mut p = 0;
        let (mut offset, mut len) = (None, None);
        while let Some(n) = be32(table, p) {
            let end = p + n as usize;
            if n < 8 || end > table.len() {
                break;
            }
            let item = &table[p..end];
            match &item[4..8] {
                b"stsz" if be32(item, 16) == Some(1) => {
                    len = match be32(item, 12) {
                        Some(0) => be32(item, 20),
                        x => x,
                    };
                }
                b"stco" if be32(item, 12) == Some(1) => offset = be32(item, 16).map(u64::from),
                b"co64" if be32(item, 12) == Some(1) && n >= 24 => {
                    offset = Some(u64::from_be_bytes(item[16..24].try_into().unwrap()))
                }
                _ => {}
            }
            p = end;
        }
        if let (Some(o), Some(len)) = (offset, len) {
            push(&mut result, o, len as usize, total, false)
        }
    }
    Some(result)
}

// Return the start of entropy data as well as the dimensions. Searching for a
// JPEG end marker before SOS would truncate a file containing an EXIF thumb.
fn jpeg(data: &[u8]) -> Option<(u32, u32, usize)> {
    if !data.starts_with(b"\xff\xd8\xff") {
        return None;
    }
    let mut p = 2;
    let mut dim = None;
    for _ in 0..128 {
        if data.get(p) != Some(&255) {
            return None;
        }
        while data.get(p) == Some(&255) {
            p += 1
        }
        let tag = *data.get(p)?;
        let n = u16::from_be_bytes(data.get(p + 1..p + 3)?.try_into().ok()?) as usize;
        if n < 2 || p + 1 + n > data.len() {
            return None;
        }
        if matches!(tag, 0xc0..=0xc2) && n >= 8 && data[p + 3] == 8 {
            let h = u16::from_be_bytes([data[p + 4], data[p + 5]]) as u32;
            let w = u16::from_be_bytes([data[p + 6], data[p + 7]]) as u32;
            if w == 0 || h == 0 || w as u64 * h as u64 > 160_000_000 {
                return None;
            }
            dim = Some((w, h));
        }
        p += n + 1;
        if tag == 0xda {
            return dim.map(|(w, h)| (w, h, p));
        }
    }
    None
}
fn jpeg_end(head: &[u8], start: usize, scan: usize, total: u64, file: &mut File) -> Option<usize> {
    let limit = (total as usize).saturating_sub(start).min(16 * 1024 * 1024);
    let prefix = head.get(start..)?;
    if let Some(end) = memmem::find(prefix.get(scan..)?, b"\xff\xd9") {
        return Some(scan + end + 2);
    }
    let mut used = prefix.len();
    if used >= limit || used == 0 {
        return None;
    }
    file.seek(SeekFrom::Start((start + used) as u64)).ok()?;
    let mut block = vec![0; 64 * 1024 + 1];
    block[0] = *prefix.last()?;
    while used < limit {
        let n = (limit - used).min(block.len() - 1);
        file.read_exact(&mut block[1..=n]).ok()?;
        if let Some(at) = memmem::find(&block[..=n], b"\xff\xd9") {
            return Some(used + at + 1);
        }
        used += n;
        block[0] = block[n];
    }
    None
}

pub(super) fn refine(index: &mut Index, head: &[u8], file: &mut File, total: u64) {
    let mut found = Vec::new();
    let mut extra = Vec::new();
    let mut seen = HashSet::new();
    for mut p in index.previews.drain(..).take(32) {
        if !valid(p.offset, p.len, total) || !seen.insert(p.offset) {
            continue;
        }
        let at = p.offset as usize;
        let len = p.len.min(96 * 1024);
        let bytes = if let Some(b) = head.get(at..at + len) {
            b
        } else {
            extra.resize(len, 0);
            if file.seek(SeekFrom::Start(p.offset)).is_err() || file.read_exact(&mut extra).is_err()
            {
                continue;
            }
            &extra[..]
        };
        if let Some((w, h, _)) = jpeg(bytes) {
            p.width = w;
            p.height = h;
            p.thumbnail = w.max(h) < 480;
            found.push(p);
        }
    }
    // Some ORF, NRW and PEF cameras store a JPEG directly in the maker note.
    if !found.iter().any(|p| p.width.max(p.height) >= 1500) {
        let mut attempts = 0;
        for at in memmem::find_iter(head, b"\xff\xd8\xff").take(48) {
            if seen.contains(&(at as u64))
                || found
                    .iter()
                    .any(|p| p.offset <= at as u64 && (at as u64) < p.offset + p.len as u64)
            {
                continue;
            }
            let Some((width, height, scan)) = jpeg(&head[at..]) else {
                continue;
            };
            if width.max(height) < 480 {
                continue;
            }
            attempts += 1;
            if attempts > 3 {
                break;
            }
            if let Some(len) = jpeg_end(head, at, scan, total, file)
                && valid(at as u64, len, total)
            {
                found.push(Preview {
                    offset: at as u64,
                    len,
                    width,
                    height,
                    thumbnail: false,
                });
            }
        }
    }
    found.sort_by_key(|p| (p.width.max(p.height), p.len));
    if let Some(big) = found.last()
        && index.info.width.max(index.info.height) < big.width.max(big.height)
    {
        index.info.width = big.width;
        index.info.height = big.height;
    }
    if let Some(i) = found.iter().position(|p| p.width.max(p.height) >= 1200) {
        found.rotate_left(i);
    }
    index.previews = found;
}

#[cfg(test)]
mod tests {
    use super::*;
    fn test_jpeg(marker: u8) -> Vec<u8> {
        let mut data = vec![
            255, 216, 255, 225, 0, 4, 255, 217, 255, marker, 0, 8, 8, 3, 0, 4, 0, 3, 255, 218, 0,
            2, 8, 2,
        ];
        data.extend_from_slice(&[255, 217]);
        data
    }
    #[test]
    fn does_not_accept_sensor_strips_or_nested_end_markers() {
        let data = test_jpeg(0xc0);
        let (w, h, start) = jpeg(&data).unwrap();
        assert_eq!((w, h), (1024, 768));
        assert!(start > 8);
        assert!(jpeg(&test_jpeg(0xc3)).is_none());
        for end in 0..start {
            assert!(jpeg(&data[..end]).is_none());
        }
        assert!(!valid(u64::MAX, 100, 1000));
    }
    #[test]
    fn camera_offsets_cannot_escape_the_file() {
        let mut raf = vec![0; 128];
        raf[..16].copy_from_slice(b"FUJIFILMCCD-RAW ");
        raf[84..88].copy_from_slice(&96u32.to_be_bytes());
        raf[88..92].copy_from_slice(&26u32.to_be_bytes());
        assert_eq!(container(&raf, 128).unwrap().previews[0].offset, 96);
        raf[84..88].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(container(&raf, 128).is_none());
        let mut cr3 = vec![0; 100];
        cr3[4..12].copy_from_slice(b"ftypcrx ");
        cr3[25..29].copy_from_slice(b"PRVW");
        cr3[21..25].copy_from_slice(&57u32.to_be_bytes());
        cr3[41..45].copy_from_slice(&26u32.to_be_bytes());
        assert_eq!(container(&cr3, 100).unwrap().previews[0].offset, 45);
        cr3[41..45].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(container(&cr3, 100).unwrap().previews.is_empty());
    }
}
