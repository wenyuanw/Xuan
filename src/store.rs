//! Keep selections, preferences and regenerable caches off the source volume.
mod index;
use crate::{
    catalog::{Catalog, Photo},
    review::{Mark, Review},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}
impl Theme {
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "跟随系统",
            Self::Light => "浅色",
            Self::Dark => "深色",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pace {
    Slow,
    #[default]
    Normal,
    Fast,
}
impl Pace {
    pub fn rate(self) -> u32 {
        match self {
            Self::Slow => 3,
            Self::Normal => 6,
            Self::Fast => 12,
        }
    }
    pub fn next(self) -> Self {
        match self {
            Self::Slow => Self::Normal,
            Self::Normal => Self::Fast,
            Self::Fast => Self::Slow,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub last_folder: PathBuf,
    pub folders: Vec<PathBuf>,
    pub last_photo: PathBuf,
    pub theme: Theme,
    pub grid_view: bool,
    pub filmstrip: bool,
    pub auto_advance: bool,
    pub pace: Pace,
    pub order: crate::order::Order,
    pub grid_width: f32,
    pub cache_grid: bool,
    pub sidebar: bool,
    pub maximized: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            last_folder: PathBuf::new(),
            folders: Vec::new(),
            last_photo: PathBuf::new(),
            theme: Theme::default(),
            grid_view: false,
            filmstrip: true,
            auto_advance: false,
            pace: Pace::default(),
            order: Default::default(),
            grid_width: crate::geometry::DEFAULT_GRID_WIDTH,
            cache_grid: true,
            sidebar: true,
            maximized: false,
        }
    }
}

#[derive(Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
struct Album {
    dir: PathBuf,
    last_file: String,
    decisions: BTreeMap<String, Mark>,
    ratings: BTreeMap<String, u8>,
}

#[derive(Clone, Debug)]
pub struct Store {
    root: PathBuf,
    saved: Arc<Mutex<Option<Saved>>>,
}

#[derive(Debug)]
struct Saved {
    snapshot: Snapshot,
    albums: Vec<SavedAlbum>,
}

#[derive(Debug, Default)]
struct SavedAlbum {
    data: Album,
    version: Option<(std::time::SystemTime, u64)>,
}

fn version(path: &Path) -> Option<(std::time::SystemTime, u64)> {
    let metadata = fs::metadata(path).ok()?;
    Some((metadata.modified().ok()?, metadata.len()))
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub catalog: Arc<Catalog>,
    pub marks: Vec<Mark>,
    pub ratings: Vec<u8>,
    pub current: Option<usize>,
    pub prefs: Preferences,
}

impl Store {
    pub fn local() -> Self {
        let base = env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(env::temp_dir);
        // Existing installations keep a single authoritative set of marks.
        let current = base.join("Xuan").join("PhotoBrowser");
        let previous = base.join("Luma").join("PhotoBrowser");
        let root = if !current.exists() && previous.is_dir() {
            previous
        } else {
            current
        };
        Self::new(root)
    }

    fn new(root: PathBuf) -> Self {
        Self {
            root,
            saved: Default::default(),
        }
    }

    pub fn thumbnails(&self, enabled: bool) -> crate::thumbnails::Thumbnails {
        crate::thumbnails::Thumbnails::new(self.root.join("grid-v1"), enabled)
    }
    pub fn preferences(&self) -> Preferences {
        read(&self.root.join("preferences.json")).unwrap_or_default()
    }

    fn directory_id(dir: &Path) -> String {
        // Stable, compact filename. Verify the full directory on load as well.
        let id = dir
            .to_string_lossy()
            .to_lowercase()
            .bytes()
            .fold(0xcbf29ce484222325u64, |hash, b| {
                (hash ^ b as u64).wrapping_mul(0x100000001b3)
            });
        format!("{id:016x}.json")
    }

    fn album(&self, dir: &Path) -> PathBuf {
        self.root.join("albums").join(Self::directory_id(dir))
    }

    fn load_album(&self, dir: &Path) -> io::Result<Album> {
        let album: Album = read(&self.album(dir))?;
        if !album.dir.as_os_str().is_empty()
            && !album
                .dir
                .to_string_lossy()
                .eq_ignore_ascii_case(&dir.to_string_lossy())
        {
            return Err(io::Error::other("相册记录与目录不匹配"));
        }
        Ok(album)
    }

    pub fn restore(&self, catalog: &Catalog, focus: Option<&Path>) -> io::Result<Review> {
        // Release the previous catalog and its lookup tables on a folder switch.
        self.saved.lock().unwrap().take();
        let mut marks = vec![Mark::None; catalog.photos.len()];
        let mut ratings = vec![0; marks.len()];
        let mut start = focus.and_then(|path| catalog.locate(path));
        for folder in &catalog.folders {
            let album = self.load_album(&folder.path)?;
            if start.is_none() && !album.last_file.is_empty() {
                start = catalog.locate(&folder.path.join(&album.last_file));
            }
            if !album.decisions.is_empty() || !album.ratings.is_empty() {
                for i in folder.range.clone() {
                    let key = catalog.photos[i].key();
                    ratings[i] = album
                        .ratings
                        .get(&key)
                        .copied()
                        .filter(|&r| r <= 5)
                        .unwrap_or_default();
                    marks[i] = album.decisions.get(&key).copied().unwrap_or_default();
                }
            }
        }
        let mut review = Review::new(marks, start.unwrap_or(0));
        review.restore_ratings(ratings);
        Ok(review)
    }

    pub fn save(&self, snapshot: &Snapshot) -> io::Result<()> {
        // Only advance the baseline after every atomic write succeeds. A failed
        // or interrupted save takes the full reconciliation path on retry.
        let mut saved = self.saved.lock().unwrap();
        let mut previous = saved
            .take()
            .filter(|s| Arc::ptr_eq(&s.snapshot.catalog, &snapshot.catalog));
        let catalog = &snapshot.catalog;
        let mut albums = Vec::with_capacity(catalog.folders.len());
        for (i, folder) in catalog.folders.iter().enumerate() {
            let current = snapshot
                .current
                .filter(|id| folder.range.contains(id))
                .map(|id| catalog.photos[id].primary.name());
            let path = self.album(&folder.path);
            if let Some(prev) = &mut previous {
                let mut cached = std::mem::take(&mut prev.albums[i]);
                let old = &prev.snapshot;
                let range = folder.range.clone();
                let moved = current.is_some_and(|name| name != cached.data.last_file);
                if !moved
                    && old.ratings[range.clone()] == snapshot.ratings[range.clone()]
                    && old.marks[range.clone()] == snapshot.marks[range.clone()]
                {
                    albums.push(cached);
                    continue;
                }
                // Another window may have saved this directory. Validate its
                // file before patching it and keep edits to unrelated photos.
                if cached.version != version(&path) {
                    cached.data = self.load_album(&folder.path)?;
                }
                if !cached.data.dir.as_os_str().is_empty() {
                    for id in range {
                        if snapshot.ratings[id] != old.ratings[id]
                            || snapshot.marks[id] != old.marks[id]
                        {
                            cached.data.update(
                                &catalog.photos[id],
                                snapshot.marks[id],
                                snapshot.ratings[id],
                            );
                        }
                    }
                    if let Some(name) = current {
                        cached.data.last_file = name.to_owned();
                    }
                    write(&path, &cached.data)?;
                    cached.version = version(&path);
                    albums.push(cached);
                    continue;
                }
            }

            // First save after a scan: reconcile replacements and stale keys.
            let old = self.load_album(&folder.path)?;
            let mut data = Album {
                dir: folder.path.clone(),
                last_file: current.unwrap_or(&old.last_file).to_owned(),
                ..Default::default()
            };
            for id in folder.range.clone() {
                if snapshot.ratings[id] > 0 || snapshot.marks[id] != Mark::None {
                    data.update(
                        &catalog.photos[id],
                        snapshot.marks[id],
                        snapshot.ratings[id],
                    );
                }
            }
            if data != old {
                write(&path, &data)?;
            }
            albums.push(SavedAlbum {
                data,
                version: version(&path),
            });
        }
        if previous
            .as_ref()
            .is_none_or(|s| s.snapshot.prefs != snapshot.prefs)
        {
            write(&self.root.join("preferences.json"), &snapshot.prefs)?;
        }
        *saved = Some(Saved {
            snapshot: snapshot.clone(),
            albums,
        });
        Ok(())
    }
}

impl Album {
    fn update(&mut self, photo: &Photo, mark: Mark, rating: u8) {
        self.set(photo.key(), mark, rating);
        // A surviving half may inherit a rating and a pick, never a reject.
        if photo.jpeg.is_some() {
            let survivor = if mark == Mark::Pick {
                Mark::Pick
            } else {
                Mark::None
            };
            for file in photo.files() {
                self.set(
                    format!("{}|{}|{}|", file.name(), file.len, file.modified),
                    survivor,
                    rating,
                );
            }
        }
    }

    fn set(&mut self, key: String, mark: Mark, rating: u8) {
        if rating > 0 {
            self.ratings.insert(key.clone(), rating);
        } else {
            self.ratings.remove(&key);
        }
        if mark != Mark::None {
            self.decisions.insert(key, mark);
        } else {
            self.decisions.remove(&key);
        }
    }
}

fn read<T: serde::de::DeserializeOwned + Default>(path: &Path) -> io::Result<T> {
    match fs::read(path) {
        Ok(data) => Ok(serde_json::from_slice(&data)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e),
    }
}

fn write(path: &Path, value: &impl Serialize) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("无效的存储路径"))?;
    fs::create_dir_all(parent)?;
    let unique = NEXT.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_extension(format!("{}-{unique}.tmp", std::process::id()));
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)?;
    let result = (|| {
        f.write_all(&serde_json::to_vec(value)?)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_names_in_different_folders_remain_independent() {
        let root = env::temp_dir().join(format!(
            "Xuan-multi-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let (first, second) = (root.join("A/100CAMERA"), root.join("B/100CAMERA"));
        let store = Store::new(root.join("state"));
        for dir in [&first, &second] {
            fs::create_dir_all(dir).unwrap();
            fs::write(dir.join("CAM1.ARW"), b"sample").unwrap();
            fs::write(dir.join("CAM1.JPG"), b"companion").unwrap();
        }
        fs::write(first.join("CAM2.ARW"), b"other").unwrap();
        fs::write(second.join("CAM2.JPG"), b"another").unwrap();
        let mut catalog = Catalog::read(&first).unwrap();
        catalog.append(Catalog::read(&second).unwrap());
        assert_eq!(catalog.photos.len(), 4);
        assert_eq!(catalog.locate(&second.join("CAM1.JPG")), Some(2));
        assert_eq!(catalog.folder_index(1), Some(0));
        assert_eq!(catalog.folder_index(2), Some(1));
        let snap = Snapshot {
            catalog: Arc::new(catalog),
            current: Some(2),
            ratings: vec![1, 3, 2, 5],
            marks: vec![Mark::Reject, Mark::None, Mark::Pick, Mark::None],
            prefs: Preferences {
                theme: Theme::Light,
                folders: vec![first.clone(), second.clone()],
                last_photo: second.join("CAM1.ARW"),
                ..Default::default()
            },
        };
        store.save(&snap).unwrap();
        let p = store.preferences();
        assert_eq!(p.folders, snap.prefs.folders);
        assert_eq!(p.theme, Theme::Light);
        let restored = store.restore(&snap.catalog, Some(&p.last_photo)).unwrap();
        assert_eq!(restored.pos, 2);
        assert_eq!(restored.marks, snap.marks);
        assert_eq!(restored.ratings, snap.ratings);
        let a = store
            .restore(&Catalog::read(&first).unwrap(), None)
            .unwrap();
        let b = store
            .restore(&Catalog::read(&second).unwrap(), None)
            .unwrap();
        assert_eq!(a.marks, [Mark::Reject, Mark::None]);
        assert_eq!(b.marks, [Mark::Pick, Mark::None]);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn incremental_save_clears_survivor_keys_and_retries_after_failure() {
        let dir = env::temp_dir().join(format!("xuan-delta-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let store = Store::new(dir.join("db"));
        for name in ["A.ARW", "A.JPG", "B.JPG"] {
            fs::write(dir.join(name), b"sample").unwrap();
        }
        let mut snapshot = Snapshot {
            catalog: Arc::new(Catalog::read(&dir).unwrap()),
            marks: vec![Mark::Pick, Mark::None],
            current: Some(0),
            ratings: vec![5, 0],
            prefs: Preferences::default(),
        };
        store.save(&snapshot).unwrap();
        let path = store.album(&dir);
        let mut external = store.load_album(&dir).unwrap();
        assert_eq!(external.decisions.len(), 3);
        external.update(&snapshot.catalog.photos[1], Mark::Pick, 2);
        write(&path, &external).unwrap();
        snapshot.marks[0] = Mark::Reject;
        snapshot.ratings[0] = 0;
        store.clone().save(&snapshot).unwrap();
        let updated = store.load_album(&dir).unwrap();
        assert_eq!(updated.decisions.len(), 2);
        assert_eq!(updated.ratings.len(), 1);
        assert_eq!(updated.ratings[&snapshot.catalog.photos[1].key()], 2);
        fs::write(&path, b"invalid").unwrap();
        snapshot.marks[0] = Mark::None;
        assert!(store.save(&snapshot).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"invalid");
        write(&path, &updated).unwrap();
        store.save(&snapshot).unwrap();
        assert!(store.load_album(&dir).unwrap().decisions.is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn original_preferences_keep_working() {
        let p: Preferences =
            serde_json::from_str(r#"{"last_folder":"C:/Pictures","filmstrip":false}"#).unwrap();
        assert_eq!(p.last_folder, PathBuf::from("C:/Pictures"));
        assert!(!p.filmstrip);
        assert!(p.folders.is_empty());
        assert_eq!(p.theme, Theme::System);
    }
    #[test]
    fn persists_across_restarts_but_does_not_reject_a_replacement() {
        let dir = env::temp_dir().join(format!(
            "Xuan-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let store = Store::new(dir.join("db"));
        fs::write(dir.join("A.ARW"), b"first").unwrap();
        fs::write(dir.join("相片.jpg"), b"second").unwrap();
        let catalog = Arc::new(Catalog::read(&dir).unwrap());
        let snap = Snapshot {
            catalog: catalog.clone(),
            marks: vec![Mark::Reject, Mark::Pick],
            current: Some(1),
            ratings: vec![5, 4],
            prefs: Preferences::default(),
        };
        store.save(&snap).unwrap();
        store.save(&snap).unwrap();
        let restored = store.restore(&catalog, None).unwrap();
        assert_eq!(restored.marks, snap.marks);
        assert_eq!(restored.ratings, snap.ratings);
        assert_eq!(restored.pos, 1);
        fs::write(dir.join("A.ARW"), b"other capture").unwrap();
        let restored = store.restore(&Catalog::read(&dir).unwrap(), None).unwrap();
        assert_eq!(restored.marks, vec![Mark::None, Mark::Pick]);
        assert_eq!(restored.ratings, [0, 4]);
        fs::remove_dir_all(dir).unwrap();
    }
}
