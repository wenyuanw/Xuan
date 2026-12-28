//! The browser counts exposures. Only one RAW and one JPEG with an unambiguous
//! common stem form a pair. No file is ever hidden by a name collision.
use std::{
    cmp::Ordering,
    collections::BTreeMap,
    ffi::OsStr,
    fs, io,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Arw,
    Dng,
    Camera,
    Jpeg,
    Other,
}

impl Kind {
    pub fn of(path: &Path) -> Option<Self> {
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "arw" => Some(Self::Arw),
            "dng" => Some(Self::Dng),
            "cr2" | "cr3" | "nef" | "nrw" | "raf" | "orf" | "rw2" | "pef" => Some(Self::Camera),
            "jpg" | "jpeg" => Some(Self::Jpeg),
            "png" | "tif" | "tiff" | "bmp" | "webp" | "heif" | "heic" => Some(Self::Other),
            _ => None,
        }
    }

    pub fn raw(self) -> bool {
        matches!(self, Self::Arw | Self::Dng | Self::Camera)
    }
}

#[derive(Clone, Debug)]
pub struct Asset {
    pub path: PathBuf,
    pub kind: Kind,
    pub len: u64,
    pub modified: u64,
}

impl Asset {
    pub fn new(path: PathBuf, meta: &fs::Metadata) -> Option<Self> {
        if !meta.is_file() || meta.file_attributes() & 0x400 != 0 {
            return None;
        }
        Some(Self {
            kind: Kind::of(&path)?,
            path,
            len: meta.len(),
            modified: meta.last_write_time(),
        })
    }

    pub fn name(&self) -> &str {
        self.path
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or_default()
    }

    pub fn ext(&self) -> String {
        self.path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_uppercase()
    }

    pub fn check_unchanged(&self) -> io::Result<()> {
        let m = fs::symlink_metadata(&self.path)?;
        if !m.is_file()
            || m.file_attributes() & 0x400 != 0
            || m.len() != self.len
            || m.last_write_time() != self.modified
        {
            return Err(io::Error::other(format!(
                "文件已变化，请刷新后重试 · {}",
                self.name()
            )));
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct Photo {
    pub primary: Asset,
    pub jpeg: Option<Asset>,
}

impl Photo {
    pub fn files(&self) -> impl Iterator<Item = &Asset> {
        std::iter::once(&self.primary).chain(&self.jpeg)
    }

    pub fn source(&self, prefer_jpeg: bool) -> &Asset {
        if prefer_jpeg || self.primary.len == 0 {
            self.jpeg.as_ref().unwrap_or(&self.primary)
        } else {
            &self.primary
        }
    }

    pub fn stem(&self) -> &str {
        self.primary
            .path
            .file_stem()
            .and_then(OsStr::to_str)
            .unwrap_or_default()
    }

    // Stale reject flags must never quietly apply to a replacement file.
    pub fn key(&self) -> String {
        let mut key = String::new();
        use std::fmt::Write;
        for f in self.files() {
            let _ = write!(key, "{}|{}|{}|", f.name(), f.len, f.modified);
        }
        key
    }

    pub fn contains_name(&self, name: &str) -> bool {
        self.files().any(|a| a.name().eq_ignore_ascii_case(name))
    }
}

#[derive(Debug)]
pub struct Folder {
    pub path: PathBuf,
    pub range: std::ops::Range<usize>,
}

impl Folder {
    pub fn label(&self) -> String {
        self.path
            .file_name()
            .unwrap_or(self.path.as_os_str())
            .to_string_lossy()
            .into_owned()
    }
}

#[derive(Debug, Default)]
pub struct Catalog {
    pub folders: Vec<Folder>,
    pub photos: Vec<Arc<Photo>>,
    pub skipped: usize,
}

// Finder sidecars can carry image extensions. Check the AppleDouble
// magic instead of dropping real photographs whose names start with ._.
fn apple_double(file: &Asset) -> bool {
    use std::io::Read;
    let mut magic = [0u8; 4];
    file.name().starts_with("._")
        && fs::File::open(&file.path)
            .and_then(|mut f| f.read_exact(&mut magic))
            .is_ok()
        && magic == [0, 5, 0x16, 7]
}

impl Catalog {
    pub fn read(dir: &Path) -> io::Result<Self> {
        let mut entries = Vec::new();
        let mut skipped = 0;
        for res in fs::read_dir(dir)? {
            let Ok(item) = res else {
                skipped += 1;
                continue;
            };
            let path = item.path();
            if Kind::of(&path).is_none() {
                continue;
            }
            let Ok(meta) = item.metadata() else {
                skipped += 1;
                continue;
            };
            if meta.is_dir() {
                continue;
            }
            if let Some(file) = Asset::new(path, &meta) {
                if file.len > 0 && !apple_double(&file) {
                    entries.push(file);
                }
            } else {
                skipped += 1;
            }
        }
        // Pairing is local to one directory. Identical stems in two
        // camera rolls must never be combined, including after a refresh.
        let photos = group(entries);
        Ok(Self {
            folders: vec![Folder {
                path: dir.to_owned(),
                range: 0..photos.len(),
            }],
            photos,
            skipped,
        })
    }

    pub fn append(&mut self, other: Self) {
        let base = self.photos.len();
        self.skipped += other.skipped;
        self.photos.extend(other.photos);
        self.folders
            .extend(other.folders.into_iter().map(|mut folder| {
                folder.range = folder.range.start + base..folder.range.end + base;
                folder
            }));
    }

    pub fn locate(&self, path: &Path) -> Option<usize> {
        let name = path.file_name()?.to_str()?;
        let parent = path.parent()?;
        let folder = self.folders.iter().find(|f| {
            f.path == parent
                || f.path
                    .to_string_lossy()
                    .eq_ignore_ascii_case(&parent.to_string_lossy())
        })?;
        folder
            .range
            .clone()
            .find(|&id| self.photos[id].contains_name(name))
    }

    pub fn paths(&self) -> Vec<PathBuf> {
        self.folders.iter().map(|f| f.path.clone()).collect()
    }

    pub fn folder_index(&self, id: usize) -> Option<usize> {
        let i = self.folders.partition_point(|f| f.range.end <= id);
        self.folders
            .get(i)
            .filter(|f| f.range.contains(&id))
            .map(|_| i)
    }

    pub fn folder_name(&self) -> String {
        match &*self.folders {
            [] => "打开文件夹".into(),
            [single] => single.label(),
            many => format!("{} 个文件夹", many.len()),
        }
    }
}

fn group(files: Vec<Asset>) -> Vec<Arc<Photo>> {
    let mut groups = BTreeMap::<String, Vec<Asset>>::new();
    for file in files {
        let key = file
            .path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        groups.entry(key).or_default().push(file);
    }
    let mut sorted: Vec<_> = groups.into_iter().collect();
    sorted.sort_unstable_by(|a, b| natural_cmp(a.0.as_bytes(), b.0.as_bytes()));
    let mut result = Vec::with_capacity(sorted.len());
    for (_, mut files) in sorted {
        files.sort_unstable_by(|a, b| a.path.cmp(&b.path));
        let raw_count = files.iter().filter(|f| f.kind.raw()).count();
        let jpg_count = files.iter().filter(|f| f.kind == Kind::Jpeg).count();
        if raw_count == 1 && jpg_count == 1 {
            let jpg = files.remove(files.iter().position(|f| f.kind == Kind::Jpeg).unwrap());
            let primary = files.remove(files.iter().position(|f| f.kind.raw()).unwrap());
            result.push(Arc::new(Photo {
                primary,
                jpeg: Some(jpg),
            }));
        }
        result.extend(files.into_iter().map(|primary| {
            Arc::new(Photo {
                primary,
                jpeg: None,
            })
        }));
    }
    result
}

pub(crate) fn natural_cmp(mut a: &[u8], mut b: &[u8]) -> Ordering {
    while let (Some(&x), Some(&y)) = (a.first(), b.first()) {
        if x.is_ascii_digit() && y.is_ascii_digit() {
            let n = a.iter().take_while(|v| v.is_ascii_digit()).count();
            let m = b.iter().take_while(|v| v.is_ascii_digit()).count();
            let aa = &a[a[..n].iter().take_while(|&&v| v == b'0').count()..n];
            let bb = &b[b[..m].iter().take_while(|&&v| v == b'0').count()..m];
            let cmp = aa.len().cmp(&bb.len()).then(aa.cmp(bb)).then(n.cmp(&m));
            if cmp != Ordering::Equal {
                return cmp;
            }
            a = &a[n..];
            b = &b[m..];
        } else {
            if x != y {
                return x.cmp(&y);
            }
            a = &a[1..];
            b = &b[1..];
        }
    }
    a.len().cmp(&b.len())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn filters_only_empty_files_directories_and_confirmed_appledouble_before_pairing() {
        let dir = std::env::temp_dir().join(format!("xuan-invalid-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        fs::create_dir(dir.join("folder.ARW")).unwrap();
        fs::write(dir.join("one.ARW"), []).unwrap();
        fs::write(dir.join("one.jpg"), b"photo").unwrap();
        fs::write(dir.join("._one.jpg"), [0, 5, 0x16, 7, 0, 2, 0, 0]).unwrap();
        fs::write(dir.join("._two.jpg"), [0xff, 0xd8, 0xff, 0xe0]).unwrap();
        let catalog = Catalog::read(&dir).unwrap();
        assert_eq!(catalog.skipped, 0);
        assert_eq!(catalog.photos.len(), 2);
        assert!(catalog.locate(&dir.join("._two.jpg")).is_some());
        let one = catalog.locate(&dir.join("one.jpg")).unwrap();
        assert_eq!(catalog.photos[one].files().count(), 1);
        assert!(catalog.locate(&dir.join("one.ARW")).is_none());
        fs::remove_dir_all(dir).unwrap();
    }

    fn fake(name: &str) -> Asset {
        let path = PathBuf::from(name);
        Asset {
            kind: Kind::of(&path).unwrap(),
            path,
            len: 1,
            modified: 1,
        }
    }

    #[test]
    fn each_camera_type_pairs_by_stem_and_never_hides_ambiguous_files() {
        assert!(Kind::of(Path::new("sample.O_rf")).is_none());
        for ext in ["cR2", "CR3", "NEF", "NRW", "rAF", "ORF", "rw2", "PEF"] {
            let raw = format!("A.{ext}");
            let grouped = group(vec![fake(&raw), fake("a.JPG")]);
            assert_eq!(grouped.len(), 1);
            assert!(grouped[0].primary.kind.raw());
            assert!(grouped[0].jpeg.is_some());
            assert_eq!(
                group(vec![fake(&raw), fake("A.DNG"), fake("A.JPG")]).len(),
                3
            );
        }
    }
    #[test]
    fn pairs_without_losing_files() {
        let groups = group(
            [
                "C10.ARW",
                "c2.ArW",
                "c2.JPG",
                "C1.png",
                "C2.png",
                "C10.jpeg",
                "C10.jpg",
                "c10.dng",
                "相机.ARW",
            ]
            .map(fake)
            .into(),
        );
        assert_eq!(groups.len(), 8);
        assert_eq!(groups.iter().flat_map(|g| g.files()).count(), 9);
        assert_eq!(groups[0].stem(), "C1");
        assert!(groups[1].contains_name("C2.JPG"));
        assert_eq!(groups[1].source(true).kind, Kind::Jpeg);
        assert_eq!(groups[1].source(false).kind, Kind::Arw);
        assert!(groups[3..].iter().all(|p| p.jpeg.is_none()));
    }

    #[test]
    fn very_long_numbers_do_not_overflow() {
        assert_eq!(
            natural_cmp(b"IMG20", b"IMG100000000000000000000000000000"),
            Ordering::Less
        );
        assert_eq!(natural_cmp(b"a000", b"a010"), Ordering::Less);
    }
}
