//! Local, regenerable grid thumbnails. No disk cache activity is scheduled
//! by the single-photo, comparison, RAW or slideshow paths.
use crate::{
    catalog::Photo,
    decode::{Decoder, Frame, Level},
    metadata::Info,
};
use std::{
    collections::hash_map::DefaultHasher,
    fs::{self, File},
    hash::{Hash, Hasher},
    io::{self, Read, Write},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        mpsc::{self, SyncSender},
    },
    thread,
};
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN,
};

const MAGIC: &[u8; 8] = b"XUANTH01";
const MAX_FILE: u64 = 2 * 1024 * 1024;
pub const LIMIT: u64 = 512 * 1024 * 1024;
const MAX_SIDE: u32 = 850;
// A full screen at the common 400 px size should fit in one write queue.
// Constrain bytes too: fine tiles can be many times larger than strip tiles.
const QUEUE_BYTES: usize = 24 * 1024 * 1024;
struct Reservation {
    queued: Arc<AtomicUsize>,
    size: usize,
}
impl Reservation {
    fn claim(queued: &Arc<AtomicUsize>, size: usize) -> Option<Self> {
        queued
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |used| {
                used.checked_add(size).filter(|&n| n <= QUEUE_BYTES)
            })
            .ok()?;
        Some(Self {
            queued: queued.clone(),
            size,
        })
    }
}
impl Drop for Reservation {
    fn drop(&mut self) {
        self.queued.fetch_sub(self.size, Ordering::Relaxed);
    }
}
const HEADER: usize = 8 + 8 + 8 + 4 + 4 + 2;
#[derive(Clone, Copy)]
pub(crate) struct Ticket {
    key: u64,
    epoch: u64,
}
struct Pending {
    ticket: Ticket,
    width: u32,
    height: u32,
    original: (u32, u32),
    orientation: u16,
    pixels: Vec<u8>,
}
struct Storage {
    root: PathBuf,
    enabled: AtomicBool,
    epoch: AtomicU64,
    lock: Mutex<()>,
    hits: AtomicU64,
}
pub struct Thumbnails {
    disk: Arc<Storage>,
    sender: OnceLock<SyncSender<(Reservation, Pending)>>,
    queued: Arc<AtomicUsize>,
}
fn hash(data: impl Hash) -> u64 {
    let mut digest = DefaultHasher::new();
    data.hash(&mut digest);
    digest.finish()
}
impl Thumbnails {
    pub fn new(root: PathBuf, enabled: bool) -> Self {
        Self {
            disk: Arc::new(Storage {
                root,
                enabled: AtomicBool::new(enabled),
                epoch: AtomicU64::new(0),
                lock: Mutex::new(()),
                hits: AtomicU64::new(0),
            }),
            sender: OnceLock::new(),
            queued: Arc::new(AtomicUsize::new(0)),
        }
    }
    pub fn enable(&self, value: bool) {
        self.disk.enabled.store(value, Ordering::Release);
        self.disk.epoch.fetch_add(1, Ordering::AcqRel);
    }
    pub fn hits(&self) -> u64 {
        self.disk.hits.load(Ordering::Relaxed)
    }
    /// Measure the same files that clear() can remove. Run on the I/O worker.
    pub fn usage(&self) -> io::Result<u64> {
        let _lock = self
            .disk
            .lock
            .lock()
            .map_err(|_| io::Error::other("缓存不可用"))?;
        visit_cache(&self.disk.root, |_, _| {})
    }
    /// Only called off the UI thread. Invalidate old queue entries, including
    /// any whose decoder was still working at the start of the clear.
    pub fn clear(&self) -> io::Result<usize> {
        let _lock = self
            .disk
            .lock
            .lock()
            .map_err(|_| io::Error::other("缓存不可用"))?;
        self.disk.epoch.fetch_add(1, Ordering::AcqRel);
        prune(&self.disk.root, 0)
    }
    pub(crate) fn ticket(&self, photo: &Photo, level: Level) -> Option<Ticket> {
        if level >= Level::Fast || !self.disk.enabled.load(Ordering::Acquire) {
            return None;
        }
        let a = &photo.primary;
        let key = hash((
            &a.path,
            a.len,
            a.modified,
            photo.jpeg.as_ref().map(|f| (&f.path, f.len, f.modified)),
            level,
        ));
        Some(Ticket {
            key,
            epoch: self.disk.epoch.load(Ordering::Acquire),
        })
    }
    pub(crate) fn missing(&self, t: Ticket) -> bool {
        self.disk.accept(t) && !self.disk.path(t).exists()
    }
    pub(crate) fn get(&self, decoder: &Decoder, t: Ticket) -> Option<Frame> {
        if !self.disk.accept(t) {
            return None;
        }
        let path = self.disk.path(t);
        let f = File::open(path).ok()?;
        let len = f.metadata().ok()?.len();
        if !(HEADER as u64 + 2..=MAX_FILE).contains(&len) {
            return None;
        }
        let mut bytes = Vec::with_capacity(len as usize);
        f.take(MAX_FILE + 1).read_to_end(&mut bytes).ok()?;
        if bytes.len() != len as usize
            || !bytes.starts_with(MAGIC)
            || bytes[8..16] != t.key.to_le_bytes()
            || bytes[16..24] != hash(&bytes[24..]).to_le_bytes()
        {
            return None;
        }
        let width = u32::from_le_bytes(bytes[24..28].try_into().ok()?);
        let height = u32::from_le_bytes(bytes[28..32].try_into().ok()?);
        let orientation = u16::from_le_bytes(bytes[32..34].try_into().ok()?);
        if width == 0 || height == 0 || width.max(height) > 65536 || orientation > 8 {
            return None;
        }
        let info = Info {
            width,
            height,
            orientation,
            ..Default::default()
        };
        let frame = decoder.cached_thumbnail(&bytes[HEADER..], info)?;
        if frame.width.max(frame.height) > MAX_SIDE {
            return None;
        }
        self.disk.hits.fetch_add(1, Ordering::Relaxed);
        Some(frame)
    }
    pub(crate) fn enqueue(&self, t: Ticket, f: &Frame) {
        if !self.disk.accept(t) || f.width.max(f.height) > MAX_SIDE || f.width == 0 || f.height == 0
        {
            return;
        }
        let Some(slot) = Reservation::claim(&self.queued, f.size()) else {
            return;
        };
        let tx = self.sender.get_or_init(|| {
            let (tx, rx) = mpsc::sync_channel::<(Reservation, Pending)>(96);
            let disk = self.disk.clone();
            let _ = thread::Builder::new()
                .name("grid-cache".into())
                .spawn(move || {
                    unsafe {
                        let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN);
                    }
                    let mut writes = 0usize;
                    for (_slot, p) in rx {
                        if !disk.accept(p.ticket) {
                            continue;
                        }
                        let Ok(bytes) = encode(&p) else { continue };
                        let Ok(_lock) = disk.lock.lock() else { break };
                        if !disk.accept(p.ticket) {
                            continue;
                        }
                        if save(&disk, p.ticket, &bytes).is_ok() {
                            if writes.is_multiple_of(128) {
                                let _ = prune(&disk.root, LIMIT);
                            }
                            writes = writes.wrapping_add(1);
                        }
                    }
                });
            tx
        });
        let _ = tx.try_send((
            slot,
            Pending {
                ticket: t,
                width: f.width,
                height: f.height,
                original: (f.info.width, f.info.height),
                orientation: f.info.orientation,
                pixels: f.pixels.clone(),
            },
        ));
    }
}
impl Storage {
    fn path(&self, t: Ticket) -> PathBuf {
        self.root.join(format!("{:016x}.xth", t.key))
    }
    fn accept(&self, t: Ticket) -> bool {
        self.enabled.load(Ordering::Acquire) && self.epoch.load(Ordering::Acquire) == t.epoch
    }
}
fn encode(p: &Pending) -> io::Result<Vec<u8>> {
    if p.pixels.len() != p.width as usize * p.height as usize * 4
        || p.pixels.as_chunks::<4>().0.iter().any(|px| px[3] != 255)
    {
        return Err(io::Error::other("non-opaque or invalid grid image"));
    }
    let mut buf = Vec::with_capacity(p.pixels.len() / 8 + HEADER);
    buf.extend_from_slice(MAGIC);
    buf.extend_from_slice(&p.ticket.key.to_le_bytes());
    buf.extend_from_slice(&0u64.to_le_bytes());
    buf.extend_from_slice(&p.original.0.to_le_bytes());
    buf.extend_from_slice(&p.original.1.to_le_bytes());
    buf.extend_from_slice(&p.orientation.to_le_bytes());
    jpeg_encoder::Encoder::new(&mut buf, 90)
        .encode(
            &p.pixels,
            p.width as u16,
            p.height as u16,
            jpeg_encoder::ColorType::Bgra,
        )
        .map_err(io::Error::other)?;
    let checksum = hash(&buf[24..]);
    buf[16..24].copy_from_slice(&checksum.to_le_bytes());
    Ok(buf)
}
fn directory_ok(root: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(root)?;
    if !meta.is_dir() || meta.file_attributes() & 0x400 != 0 {
        return Err(io::Error::other("缓存目录不可用"));
    }
    Ok(())
}
fn save(storage: &Storage, t: Ticket, bytes: &[u8]) -> io::Result<()> {
    fs::create_dir_all(&storage.root)?;
    directory_ok(&storage.root)?;
    let path = storage.path(t);
    let tmp = path.with_extension(format!("{}.part", std::process::id()));
    let mut f = File::create_new(&tmp)?;
    let result = f.write_all(bytes);
    drop(f);
    let result = result.and_then(|()| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
/// Only remove generated files in this one non-linked, versioned directory.
fn visit_cache(root: &Path, mut visit: impl FnMut(fs::DirEntry, fs::Metadata)) -> io::Result<u64> {
    if !root.try_exists()? {
        return Ok(0);
    }
    directory_ok(root)?;
    let mut total = 0u64;
    for item in fs::read_dir(root)? {
        let item = item?;
        let name = item.file_name();
        let Some(hex) = name.to_str().and_then(|s| s.strip_suffix(".xth")) else {
            continue;
        };
        if hex.len() != 16 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let m = item.metadata()?;
        if !m.is_file() || m.file_attributes() & 0x400 != 0 {
            continue;
        }
        total = total.saturating_add(m.len());
        visit(item, m);
    }
    Ok(total)
}

fn prune(root: &Path, limit: u64) -> io::Result<usize> {
    let mut entries = Vec::new();
    let mut total = visit_cache(root, |item, m| {
        entries.push((m.last_write_time(), m.len(), item.path()));
    })?;
    entries.sort_unstable_by_key(|e| e.0);
    let mut removed = 0;
    for (_, size, path) in entries {
        if limit > 0 && total <= limit {
            break;
        }
        fs::remove_file(path)?;
        total = total.saturating_sub(size);
        removed += 1;
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{Asset, Kind};
    #[test]
    fn queue_reserves_bytes_before_cloning_and_immediately_releases_dropped_jobs() {
        let queued = Arc::new(AtomicUsize::new(0));
        let loads: Vec<_> = (0..40)
            .map(|_| Reservation::claim(&queued, 400 * 267 * 4).unwrap())
            .collect();
        assert!(Reservation::claim(&queued, QUEUE_BYTES).is_none());
        assert!(Reservation::claim(&queued, usize::MAX).is_none());
        drop(loads);
        let (tx, _rx) = mpsc::sync_channel(0);
        let _ = tx.try_send(Reservation::claim(&queued, QUEUE_BYTES).unwrap());
        assert_eq!(queued.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn roundtrip_keeps_orientation_and_rejects_stale_and_corrupt_data() {
        let root = std::env::temp_dir().join(format!(
            "xuan-grid-{}-{:?}",
            std::process::id(),
            thread::current().id()
        ));
        let disk = Thumbnails::new(root.clone(), true);
        let mut photo = Photo {
            primary: Asset {
                path: "data/one.arw".into(),
                kind: Kind::Arw,
                len: 400,
                modified: 6,
            },
            jpeg: None,
        };
        assert!(disk.ticket(&photo, Level::Fast).is_none());
        let t = disk.ticket(&photo, Level::Grid).unwrap();
        let viewer = Decoder::new().unwrap();
        let mut p = Pending {
            ticket: t,
            original: (6240, 4168),
            orientation: 6,
            width: 16,
            height: 8,
            pixels: vec![255; 16 * 8 * 4],
        };
        let mut bytes = encode(&p).unwrap();
        save(&disk.disk, t, &bytes).unwrap();
        let result = disk.get(&viewer, t).unwrap();
        assert_eq!(result.oriented(), (8, 16));
        assert_eq!(result.info.width, 6240);
        photo.primary.modified += 1;
        let other = disk.ticket(&photo, Level::Grid).unwrap();
        assert!(disk.get(&viewer, other).is_none());
        bytes[HEADER + 3] ^= 1;
        save(&disk.disk, t, &bytes).unwrap();
        assert!(disk.get(&viewer, t).is_none());
        let marker = root.join("keep.txt");
        fs::write(&marker, "keep").unwrap();
        assert_eq!(disk.usage().unwrap(), bytes.len() as u64);
        assert_eq!(disk.clear().unwrap(), 1);
        assert_eq!(disk.usage().unwrap(), 0);
        assert!(marker.is_file());
        assert!(!disk.disk.accept(t));
        disk.enable(false);
        assert!(disk.ticket(&photo, Level::Grid).is_none());
        p.pixels[3] = 0;
        assert!(encode(&p).is_err());
        fs::remove_file(marker).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
