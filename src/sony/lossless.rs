//! SOF3, 14 bits, one interleaved scan with four equally sampled RGGB
//! components and predictor 1 (ITU-T T.81 Annex H). Other layouts return
//! None to the caller, which can use the system's general-purpose decoder.
use super::{STRIDE, TILE};

const SOF: &[u8] = &[
    0xff, 0xd8, 0xff, 0xc3, 0, 20, 14, 1, 0, 1, 0, 4, 1, 0x11, 0, 2, 0x11, 0, 3, 0x11, 0, 4, 0x11,
    0,
];
const SCAN: &[u8] = &[0xff, 0xda, 0, 14, 4, 1, 0, 2, 0, 3, 0, 4, 0, 1, 0, 0];
const PREFIX: usize = 10;
const SIZE: usize = 1 << PREFIX;

#[derive(Clone, Copy, Default)]
struct Code {
    mask: u16,
    bits: u8,
}

fn table(lengths: &[u8], categories: &[u8]) -> Option<[Code; SIZE]> {
    let mut codes = [Code::default(); SIZE];
    let mut symbols = categories.iter();
    let mut next = 0usize;
    for (depth, count) in lengths.iter().enumerate() {
        for _ in 0..*count {
            let len = depth + 1;
            let &category = symbols.next()?;
            if len > PREFIX || category > 14 {
                return None;
            }
            let end = next + (SIZE >> len);
            let code = Code {
                mask: (1u16 << category) - 1,
                bits: len as u8 + category,
            };
            codes.get_mut(next..end)?.fill(code);
            next = end;
        }
    }
    (next > 0 && next < SIZE && symbols.next().is_none()).then_some(codes)
}

// Remove byte stuffing once per tile. The inner predictor then needs just
// one unaligned big-endian word for each code and its following signed bits.
fn entropy(bytes: &[u8], out: &mut Vec<u8>) -> Option<usize> {
    out.clear();
    let mut start = 0;
    for ff in memchr::memchr_iter(0xff, bytes) {
        match *bytes.get(ff + 1)? {
            0 => {
                out.extend_from_slice(&bytes[start..=ff]);
                start = ff + 2;
            }
            0xd9 => {
                out.extend_from_slice(&bytes[start..ff]);
                let size = out.len() * 8;
                out.extend_from_slice(&[0; 4]);
                return Some(size);
            }
            _ => return None,
        }
    }
    None
}

struct Bits<'a> {
    codes: &'a [Code; SIZE],
    bytes: &'a [u8],
    pos: usize,
}
impl Bits<'_> {
    #[inline(always)]
    fn difference(&mut self) -> Option<i32> {
        let start = self.pos >> 3;
        let word =
            u32::from_be_bytes(*self.bytes.get(start..)?.first_chunk::<4>()?) << (self.pos & 7);
        let code = self.codes[(word >> (32 - PREFIX)) as usize];
        if code.bits == 0 {
            return None;
        }
        self.pos += code.bits as usize;
        let mask = code.mask as i32;
        let raw = (word >> (32 - code.bits)) as i32 & mask;
        Some(if raw <= mask / 2 { raw - mask } else { raw })
    }
}

pub(super) fn unpack(
    data: &[u8],
    scratch: &mut Vec<u8>,
    rows: &mut [u16],
    column: usize,
) -> Option<()> {
    let header = data
        .strip_prefix(SOF)?
        .strip_prefix(&[0xff, 0xc4, 0, 34, 0])?;
    let codes = table(header.get(..16)?, header.get(16..31)?)?;
    let scan = header.get(31..)?.strip_prefix(SCAN)?;
    let total = entropy(scan, scratch)?;
    let mut bits = Bits {
        codes: &codes,
        bytes: scratch,
        pos: 0,
    };
    let mut above = [8192i32; 4];
    let mut range = 0;
    for pair in rows.as_chunks_mut::<{ STRIDE * 2 }>().0 {
        let (top, bottom) = pair.split_at_mut(STRIDE);
        let top = &mut top[column..column + TILE];
        let bottom = &mut bottom[column..column + TILE];
        let mut prev = above;
        for x in (0..TILE).step_by(2) {
            for value in &mut prev {
                *value += bits.difference()?;
                range |= *value;
            }
            if x == 0 {
                above = prev;
            }
            top[x] = prev[0] as u16;
            top[x + 1] = prev[1] as u16;
            bottom[x] = prev[2] as u16;
            bottom[x + 1] = prev[3] as u16;
        }
    }
    // Only the final partial byte may be padding. Invalid differences or
    // an incomplete scan must never produce a superficially valid picture.
    ((0..16384).contains(&range) && total.checked_sub(bits.pos)? < 8).then_some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_extension_and_byte_stuffing() {
        let mut out = vec![];
        assert_eq!(
            entropy(&[0x15, 0xff, 0, 0x32, 0xff, 0xd9, 0xff], &mut out),
            Some(24)
        );
        assert_eq!(out[..3], [0x15, 0xff, 0x32]);
        assert!(entropy(&[0xff, 0xff, 0xd9], &mut out).is_none());
        let codes = table(&[1], &[3]).unwrap();
        let mut b = Bits {
            codes: &codes,
            bytes: &[0x07, 0x34, 0, 0, 0],
            pos: 0,
        };
        for diff in [-7, 7, -4, 4] {
            assert_eq!(b.difference(), Some(diff));
        }
    }
    #[test]
    fn decoded_rows_restart_from_the_site_above_not_the_previous_row_end() {
        let mut data = SOF.to_vec();
        data.extend_from_slice(&[0xff, 0xc4, 0, 34, 0]);
        let mut lengths = [0; 16];
        lengths[3] = 15;
        data.extend_from_slice(&lengths);
        data.extend(0..15);
        data.extend_from_slice(SCAN);
        // All categories have 4-bit codes. Two groups with nonzero
        // differences, then a flat remainder. No camera data required.
        let mut prefix = 0u64;
        for bit in [1, 0, 0, 1, 1, 1, 1, 1] {
            prefix = prefix << 5 | 2 | bit;
        }
        data.extend_from_slice(&prefix.to_be_bytes()[3..]);
        data.resize(data.len() + (TILE * TILE - 8) / 2, 0);
        data.extend_from_slice(&[0xff, 0xd9]);
        let mut scratch = vec![];
        let mut rows = vec![0; STRIDE * TILE];
        unpack(&data, &mut scratch, &mut rows, 0).unwrap();
        assert_eq!(rows[..4], [8193, 8191, 8194, 8192]);
        assert_eq!(rows[STRIDE..STRIDE + 4], [8191, 8193, 8192, 8194]);
        assert_eq!(rows[STRIDE * 2..STRIDE * 2 + 4], [8193, 8191, 8193, 8191]);
        data.remove(data.len() - 3);
        assert!(unpack(&data, &mut scratch, &mut rows, 0).is_none());
    }
    #[test]
    fn rejects_invalid_prefix_and_truncated_streams() {
        assert!(table(&[3], &[1, 2, 3]).is_none());
        assert!(table(&[1], &[15]).is_none());
        let codes = table(&[1], &[1]).unwrap();
        let mut b = Bits {
            codes: &codes,
            bytes: &[255; 4],
            pos: 0,
        };
        assert!(b.difference().is_none());
        b.pos = 8;
        assert!(b.difference().is_none());
    }
}
