//! Exact, whole-exposure comparison. Size and fingerprints only reduce the
//! candidate set. Every match is proved by comparing the original bytes.
use crate::{
    catalog::{Asset, Catalog, Photo},
    task::Control,
};
use std::{
    collections::{BTreeMap, HashSet, hash_map::DefaultHasher},
    fs::{File, OpenOptions},
    hash::Hasher,
    io::{self, Read},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    sync::atomic::{AtomicUsize, Ordering},
};
use windows::Win32::{
    Foundation::HANDLE,
    Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, FILE_SHARE_READ, GetFileInformationByHandle,
    },
};

#[derive(Default, Debug)]
pub struct Report {
    pub groups: Vec<Vec<usize>>,
    pub skipped: usize,
}

const CHUNK: usize = 256 * 1024;
#[cfg(test)]
mod tests;
type Identity = (u32, u32, u32);

fn open(asset: &Asset) -> io::Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ.0)
        .open(&asset.path)?;
    asset.check_unchanged()?;
    Ok(file)
}

fn identity(file: &File) -> io::Result<Identity> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the borrowed handle is live for this call and info is writable.
    unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info) }?;
    Ok((
        info.dwVolumeSerialNumber,
        info.nFileIndexHigh,
        info.nFileIndexLow,
    ))
}

struct Compare<'a> {
    gate: &'a Control,
    left: Vec<u8>,
    right: Vec<u8>,
}
impl<'a> Compare<'a> {
    fn new(gate: &'a Control) -> Self {
        Self {
            gate,
            left: vec![0; CHUNK],
            right: vec![0; CHUNK],
        }
    }
    fn ready(&self) -> io::Result<()> {
        if self.gate.ready() {
            Ok(())
        } else {
            Err(io::ErrorKind::Interrupted.into())
        }
    }

    fn fingerprint(
        &mut self,
        photo: &Photo,
        seen: &mut HashSet<Identity>,
        hash: bool,
    ) -> io::Result<u64> {
        let mut h = DefaultHasher::new();
        for a in photo.files() {
            self.ready()?;
            let mut f = open(a)?;
            // Do not count the same underlying file twice through drive aliases
            // or hard links. It would not be a separately reclaimable copy.
            if !seen.insert(identity(&f)?) {
                return Err(io::Error::other("文件重复引用"));
            }
            if hash {
                let mut left = a.len;
                while left > 0 {
                    self.ready()?;
                    let n = left.min(CHUNK as u64) as usize;
                    f.read_exact(&mut self.left[..n])?;
                    h.write(&self.left[..n]);
                    left -= n as u64;
                }
            }
        }
        Ok(h.finish())
    }

    fn equal(&mut self, a: &Photo, b: &Photo) -> io::Result<bool> {
        if a.jpeg.is_some() != b.jpeg.is_some() {
            return Ok(false);
        }
        for (x, y) in a.files().zip(b.files()) {
            if x.len != y.len || x.len == 0 {
                return Ok(false);
            }
            self.ready()?;
            let (mut f, mut g) = (open(x)?, open(y)?);
            if identity(&f)? == identity(&g)? {
                return Ok(false);
            }
            let mut left = x.len;
            while left > 0 {
                self.ready()?;
                let n = left.min(CHUNK as u64) as usize;
                f.read_exact(&mut self.left[..n])?;
                g.read_exact(&mut self.right[..n])?;
                if self.left[..n] != self.right[..n] {
                    return Ok(false);
                }
                left -= n as u64;
            }
        }
        Ok(true)
    }
}

pub fn scan(
    album: &Catalog,
    ids: &[usize],
    gate: &Control,
    progress: &AtomicUsize,
) -> io::Result<Report> {
    let mut result = Report::default();
    let mut sizes = BTreeMap::new();
    let mut cmp = Compare::new(gate);
    for &id in ids {
        cmp.ready()?;
        let p = &album.photos[id];
        let size = (p.primary.len, p.jpeg.as_ref().map(|a| a.len));
        sizes.entry(size).or_insert_with(Vec::new).push(id);
    }
    let mut seen = HashSet::new();
    for candidates in sizes.into_values() {
        if candidates.len() == 1 {
            progress.fetch_add(1, Ordering::Relaxed);
            continue;
        }
        // For a pair, go directly to the byte comparison. In dense buckets
        // (e.g. fixed-size camera RAWs), avoid comparing every possible pair.
        let hash = candidates.len() > 2;
        let mut buckets = BTreeMap::<u64, Vec<Vec<usize>>>::new();
        for id in candidates {
            cmp.ready()?;
            let p = &album.photos[id];
            let examined = (|| -> io::Result<()> {
                let fingerprint = cmp.fingerprint(p, &mut seen, hash)?;
                let groups = buckets.entry(fingerprint).or_default();
                for group in groups.iter_mut() {
                    if cmp.equal(&album.photos[group[0]], p)? {
                        group.push(id);
                        return Ok(());
                    }
                }
                groups.push(vec![id]);
                Ok(())
            })();
            if examined.is_err() {
                cmp.ready()?;
                result.skipped += 1;
            }
            progress.fetch_add(1, Ordering::Relaxed);
        }
        result
            .groups
            .extend(buckets.into_values().flatten().filter(|g| g.len() > 1));
    }
    result.groups.sort_by_key(|g| g[0]);
    Ok(result)
}

/// Re-read the chosen survivor and every proposed copy immediately before
/// marking. A stale or unreadable file invalidates the entire proposed edit.
pub fn verify(
    album: &Catalog,
    pairs: &[(usize, usize)],
    gate: &Control,
    progress: &AtomicUsize,
) -> io::Result<()> {
    let mut cmp = Compare::new(gate);
    for &(keep, copy) in pairs {
        if !cmp.equal(&album.photos[keep], &album.photos[copy])? {
            return Err(io::Error::other("原文件不再相同"));
        }
        progress.fetch_add(1, Ordering::Relaxed);
    }
    for &(keep, copy) in pairs {
        cmp.ready()?;
        for f in album.photos[keep].files().chain(album.photos[copy].files()) {
            f.check_unchanged()?;
        }
    }
    Ok(())
}
