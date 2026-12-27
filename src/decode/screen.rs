//! One immutable camera preview per exposure in the navigation window.
//! Only worker threads wait for the initial read. The UI only polls get().
use super::{Asset, Decoder, Frame, Index, Info, Level, OnceLock};
use std::{
    fs::File,
    io::Read,
    path::{Component, Prefix},
    sync::Mutex,
    time::{Duration, Instant},
};

const INITIAL: usize = 512 * 1024;
const MAX_BYTES: usize = 768 * 1024;

struct Data {
    bytes: Box<[u8]>,
    info: Info,
}

// A slow buffered miss can take considerably longer than a single aligned
// read. Re-sample the normal path after a short run. No disk access is made
// while the policy lock is held.
#[derive(Default)]
struct Probe {
    letter: u8,
    slow: u8,
    remaining: u8,
    disabled: bool,
}

impl Probe {
    fn take(&mut self, drive: u8) -> bool {
        if self.letter != drive {
            *self = Self {
                letter: drive,
                ..Self::default()
            };
        }
        if self.remaining == 0 {
            return false;
        }
        self.remaining -= 1;
        true
    }

    fn observe(&mut self, drive: u8, slow: bool) {
        if self.letter != drive || self.disabled || self.remaining > 0 {
            return;
        }
        self.slow = if slow { self.slow + 1 } else { 0 };
        if self.slow >= 2 {
            self.remaining = 96;
            self.slow = 0;
        }
    }
}

#[derive(Default)]
pub(crate) struct ReadPolicy(Mutex<Option<Probe>>);

impl ReadPolicy {
    pub fn sustained(&self, on: bool) {
        let mut state = self.0.lock().unwrap();
        if !on {
            *state = None;
        } else {
            state.get_or_insert_with(Probe::default);
        }
    }

    fn read(&self, asset: &Asset) -> Option<Data> {
        #[cfg(feature = "disk-bench")]
        if disk_bench() {
            return Screen::direct(asset);
        }
        let letter = match asset.path.components().next() {
            Some(Component::Prefix(pre)) if asset.len >= MAX_BYTES as u64 => match pre.kind() {
                Prefix::Disk(d) | Prefix::VerbatimDisk(d) => d,
                _ => return Screen::buffered(asset),
            },
            _ => return Screen::buffered(asset),
        };
        let direct = self.0.lock().unwrap().as_mut().map(|p| p.take(letter));
        match direct {
            None => return Screen::buffered(asset),
            Some(true) => {
                if let Some(data) = Screen::direct(asset) {
                    return Some(data);
                }
                // Alignment, driver or preview layout not suitable. Stay
                // buffered for the rest of this run and retry this same file.
                if let Some(p) = self.0.lock().unwrap().as_mut()
                    && p.letter == letter
                {
                    p.disabled = true;
                    p.remaining = 0;
                }
                return Screen::buffered(asset);
            }
            Some(false) => {}
        }
        let start = Instant::now();
        let data = Screen::buffered(asset)?;
        let slow = start.elapsed() >= Duration::from_millis(7)
            && data.info.camera == "ILCE-6700"
            && fixed_disk(letter);
        if let Some(p) = self.0.lock().unwrap().as_mut() {
            p.observe(letter, slow);
        }
        Some(data)
    }
}

fn fixed_disk(letter: u8) -> bool {
    use windows::{Win32::Storage::FileSystem::GetDriveTypeW, core::PCWSTR};
    const DRIVE_FIXED: u32 = 3;
    let root = [letter as u16, b':' as u16, b'\\' as u16, 0];
    unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) == DRIVE_FIXED }
}

#[derive(Default)]
pub(crate) struct Screen(OnceLock<Option<Data>>);

impl Screen {
    fn buffered(asset: &Asset) -> Option<Data> {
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

    pub fn prepare(&self, asset: &Asset, policy: &ReadPolicy) {
        self.0.get_or_init(|| policy.read(asset));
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

    pub fn decode(
        &self,
        d: &Decoder,
        asset: &Asset,
        level: Level,
        policy: &ReadPolicy,
    ) -> Option<Frame> {
        let data = self.0.get_or_init(|| policy.read(asset)).as_ref()?;
        Decoder::embedded(&d.factory, &data.bytes, level, data.info.clone()).ok()
    }
}

// Forced direct I/O and the following counters are test-build options.
#[cfg(feature = "disk-bench")]
use std::sync::atomic::AtomicUsize;
#[cfg(feature = "disk-bench")]
static READS: AtomicUsize = AtomicUsize::new(0);
#[cfg(feature = "disk-bench")]
static MISSES: AtomicUsize = AtomicUsize::new(0);

#[cfg(feature = "disk-bench")]
pub fn disk_counts() -> (usize, usize, bool) {
    use std::sync::atomic::Ordering::Relaxed;
    (READS.load(Relaxed), MISSES.load(Relaxed), disk_bench())
}

#[cfg(feature = "disk-bench")]
fn disk_bench() -> bool {
    static ACTIVE: OnceLock<bool> = OnceLock::new();
    *ACTIVE.get_or_init(|| {
        std::env::var_os("XUAN_PROFILE").is_some()
            && std::env::var("XUAN_DISK_BENCH").as_deref() == Ok("1")
    })
}

impl Screen {
    fn direct(asset: &Asset) -> Option<Data> {
        let result = Self::unbuffered(asset);
        #[cfg(feature = "disk-bench")]
        {
            let counter = if result.is_some() { &READS } else { &MISSES };
            counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        result
    }

    fn unbuffered(asset: &Asset) -> Option<Data> {
        use std::os::windows::fs::OpenOptionsExt;
        use windows::Win32::Storage::FileSystem::FILE_FLAG_NO_BUFFERING;
        let mut file = File::options()
            .read(true)
            .custom_flags(FILE_FLAG_NO_BUFFERING.0)
            .open(&asset.path)
            .ok()?;
        // The full slice, address and file offset are all 4 KiB aligned.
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
    fn direct_reads_require_consecutive_slow_samples_and_expire() {
        let mut probe = Probe::default();
        assert!(!probe.take(b'D'));
        probe.observe(b'D', true);
        probe.observe(b'D', false);
        probe.observe(b'D', true);
        assert!(!probe.take(b'D'));
        probe.observe(b'D', true);
        assert!((0..96).all(|_| probe.take(b'D')));
        assert!(!probe.take(b'D'));
        probe.observe(b'D', true);
        probe.observe(b'D', true);
        assert!(probe.take(b'D'));
        assert!(!probe.take(b'E'));
        assert!(!probe.take(b'D'));
    }

    #[test]
    fn ending_the_run_resets_io_history() {
        let policy = ReadPolicy::default();
        policy.sustained(true);
        {
            let mut state = policy.0.lock().unwrap();
            let probe = state.as_mut().unwrap();
            probe.take(b'C');
            probe.observe(b'C', true);
            probe.observe(b'C', true);
            assert!(probe.take(b'C'));
        }
        policy.sustained(false);
        assert!(policy.0.lock().unwrap().is_none());
        policy.sustained(true);
        assert!(!policy.0.lock().unwrap().as_mut().unwrap().take(b'C'));
    }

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
        slot.prepare(&asset, &ReadPolicy::default());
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
            let mut data = vec![0; INITIAL + 128];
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
            let preview = Screen::buffered(&asset).unwrap();
            assert_eq!(&*preview.bytes, &data[offset..offset + 20]);
        }
        drop(file);
        std::fs::remove_file(&path).unwrap();
    }
}
