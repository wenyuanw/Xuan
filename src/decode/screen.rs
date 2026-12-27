//! One immutable camera preview per exposure in the navigation window.
//! Only worker threads wait for the initial read. The UI only polls get().
use super::{Asset, Decoder, Frame, Index, Info, Level, OnceLock};
use std::{fs::File, io::Read};

const INITIAL: usize = 704 * 1024;
const MAX_BYTES: usize = 768 * 1024;

struct Data {
    bytes: Box<[u8]>,
    info: Info,
}

#[derive(Default)]
pub(crate) struct Screen(OnceLock<Option<Data>>);

impl Screen {
    fn read(asset: &Asset) -> Option<Data> {
        #[cfg(feature = "disk-bench")]
        if disk_bench() {
            let preview = Self::unbuffered(asset);
            let counter = if preview.is_some() { &READS } else { &MISSES };
            counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return preview;
        }
        let mut file = File::open(&asset.path).ok()?;
        let mut head = vec![0; INITIAL.min(asset.len as usize)];
        file.read_exact(&mut head).ok()?;
        let index = Index::parse(&head, asset.len);
        let p = index.pick(false)?;
        if p.thumbnail || p.len > MAX_BYTES {
            return None;
        }
        let mut tail = vec![];
        let data = p.bytes(&mut file, &head, &mut tail).ok()?;
        if !data.starts_with(b"\xff\xd8") {
            return None;
        }
        let bytes = if p.offset as usize + p.len <= head.len() {
            Box::from(data)
        } else {
            tail.into_boxed_slice()
        };
        Some(Data {
            bytes,
            info: index.info,
        })
    }

    pub fn prepare(&self, asset: &Asset) {
        self.0.get_or_init(|| Self::read(asset));
    }

    pub fn ready(&self) -> bool {
        self.0.get().is_some()
    }

    pub fn size(&self) -> usize {
        self.0
            .get()
            .and_then(Option::as_ref)
            .map_or(0, |p| p.bytes.len())
    }

    pub fn decode(&self, d: &Decoder, asset: &Asset, level: Level) -> Option<Frame> {
        let data = self.0.get_or_init(|| Self::read(asset)).as_ref()?;
        Decoder::embedded(&d.factory, &data.bytes, level, data.info.clone()).ok()
    }
}

// This code is excluded from normal builds. It bypasses Windows' file data
// cache for ARW screen previews only, without flushing anyone else's cache.
#[cfg(feature = "disk-bench")]
use std::sync::atomic::AtomicUsize;
#[cfg(feature = "disk-bench")]
static READS: AtomicUsize = AtomicUsize::new(0);
#[cfg(feature = "disk-bench")]
static MISSES: AtomicUsize = AtomicUsize::new(0);

#[cfg(feature = "disk-bench")]
pub fn disk_counts() -> Option<(usize, usize)> {
    use std::sync::atomic::Ordering::Relaxed;
    disk_bench().then(|| (READS.load(Relaxed), MISSES.load(Relaxed)))
}

#[cfg(feature = "disk-bench")]
fn disk_bench() -> bool {
    static ACTIVE: OnceLock<bool> = OnceLock::new();
    *ACTIVE.get_or_init(|| {
        std::env::var_os("XUAN_PROFILE").is_some()
            && std::env::var("XUAN_DISK_BENCH").as_deref() == Ok("1")
    })
}

#[cfg(feature = "disk-bench")]
impl Screen {
    fn unbuffered(asset: &Asset) -> Option<Data> {
        use std::os::windows::fs::OpenOptionsExt;
        use windows::Win32::Storage::FileSystem::FILE_FLAG_NO_BUFFERING;
        let mut file = File::options()
            .read(true)
            .custom_flags(FILE_FLAG_NO_BUFFERING.0)
            .open(&asset.path)
            .ok()?;
        // Load a single aligned region covering the whole screen preview of
        // the test camera. The profile switch must be explicit on each run.
        const ALIGN: usize = 4096;
        let mut bytes = vec![0; MAX_BYTES + ALIGN - 1];
        let start = bytes.as_ptr().align_offset(ALIGN);
        let head = &mut bytes[start..start + MAX_BYTES];
        file.read_exact(head).ok()?;
        let index = Index::parse(head, asset.len);
        let p = index.pick(false)?;
        let offset = p.offset as usize;
        let bytes = head.get(offset..offset.checked_add(p.len)?)?;
        if p.thumbnail || !bytes.starts_with(b"\xff\xd8") {
            return None;
        }
        Some(Data {
            bytes: bytes.into(),
            info: index.info,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Kind;
    use std::io::Write;

    #[test]
    fn missing_file_is_not_read_repeatedly_and_allows_decoder_fallback() {
        let slot = Screen::default();
        let asset = Asset {
            path: Default::default(),
            kind: Kind::Arw,
            len: 100,
            modified: 0,
        };
        assert!(!slot.ready());
        slot.prepare(&asset);
        assert!(slot.ready());
        assert_eq!(slot.size(), 0);
        assert!(slot.0.get_or_init(|| panic!("slot was lost")).is_none());
    }

    #[test]
    fn shared_preview_including_the_overflow_has_exactly_the_indexed_length() {
        let path =
            std::env::temp_dir().join(format!("xuan-preview-test-{}.ARW", std::process::id()));
        let mut file = File::create_new(&path).unwrap();
        for offset in [1024, INITIAL - 2, INITIAL + 10] {
            let mut data = vec![0; MAX_BYTES];
            data[..10].copy_from_slice(b"II*\0\x08\0\0\0\x02\0");
            for (i, (tag, value)) in [(513u16, offset as u32), (514, 20)].into_iter().enumerate() {
                let pos = 10 + 12 * i;
                data[pos..pos + 2].copy_from_slice(&tag.to_le_bytes());
                data[pos + 2..pos + 8].copy_from_slice(&[4, 0, 1, 0, 0, 0]);
                data[pos + 8..pos + 12].copy_from_slice(&value.to_le_bytes());
            }
            data[offset..offset + 2].copy_from_slice(b"\xff\xd8");
            data[offset + 19] = 73;
            use std::io::Seek;
            file.rewind().unwrap();
            file.write_all(&data).unwrap();
            let asset = Asset {
                path: path.clone(),
                kind: Kind::Arw,
                len: data.len() as u64,
                modified: 0,
            };
            let preview = Screen::read(&asset).unwrap();
            assert_eq!(&*preview.bytes, &data[offset..offset + 20]);
        }
        drop(file);
        std::fs::remove_file(&path).unwrap();
    }
}
