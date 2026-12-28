use super::{Store, read, write};
use crate::{catalog::Catalog, metadata::Info, order};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::PathBuf};

#[derive(Default, Deserialize, Serialize)]
struct Index<T> {
    dir: PathBuf,
    entries: HashMap<String, T>,
}

impl Store {
    /// Called on the metadata worker. Keep catalog order even when an insertion
    /// shifts every subsequent ID. A completed folder survives cancellation.
    pub fn index(&self, catalog: &Catalog, mut ready: impl FnMut(usize) -> bool) -> Vec<Info> {
        let mut result = Vec::with_capacity(catalog.photos.len());
        let mut buf = Vec::new();
        for folder in &catalog.folders {
            if !ready(result.len()) {
                break;
            }
            let path = self
                .root
                .join("exif-v1")
                .join(Self::directory_id(&folder.path));
            let mut cached = read::<Index<Info>>(&path)
                .ok()
                .filter(|i| i.dir == folder.path)
                .unwrap_or_default()
                .entries;
            let mut keys = Vec::with_capacity(folder.range.len());
            let mut changed = cached.len() != folder.range.len();
            for id in folder.range.clone() {
                if !ready(id) {
                    return result;
                }
                let photo = &catalog.photos[id];
                let key = photo.key();
                if let Some(info) = cached.remove(&key) {
                    result.push(info);
                    keys.push((key, id));
                } else {
                    let (info, complete) = order::inspect(photo, &mut buf);
                    result.push(info);
                    if complete {
                        keys.push((key, id));
                    }
                    changed = true;
                }
            }
            if changed && ready(result.len()) {
                let index = Index {
                    dir: folder.path.clone(),
                    entries: keys
                        .into_iter()
                        .map(|(key, id)| (key, &result[id]))
                        .collect(),
                };
                // A corrupt or unwritable cache must never prevent filtering.
                let _ = write(&path, &index);
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn incremental_by_pair_even_when_ids_shift_and_retry_failed_reads() {
        let dir = std::env::temp_dir().join(format!("xuan-index-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let store = Store::new(dir.join("db"));
        let cache = store.root.join("exif-v1").join(Store::directory_id(&dir));
        let scan = || Catalog::read(&dir).unwrap();
        for name in ["B.ARW", "B.JPG", "C.JPG"] {
            fs::write(dir.join(name), b"no date").unwrap();
        }
        let initial = scan();
        assert_eq!(store.index(&initial, |_| true), vec![Info::default(); 2]);
        let mut index: Index<Info> = read(&cache).unwrap();
        assert_eq!(index.entries.len(), 2);
        // Sentinels show that an unchanged item was not re-read from disk.
        for value in index.entries.values_mut() {
            value.camera = "cached".into();
        }
        write(&cache, &index).unwrap();
        fs::write(dir.join("A.JPG"), b"added").unwrap();
        fs::write(dir.join("B.JPG"), b"changed companion").unwrap();
        let updated = scan();
        let info = Store::new(store.root.clone()).index(&updated, |_| true);
        assert_eq!(info.len(), 3);
        assert_eq!(info[0].camera, "");
        assert_eq!(info[1].camera, "");
        assert_eq!(info[2].camera, "cached");
        let old = fs::read(&cache).unwrap();
        fs::remove_file(dir.join("A.JPG")).unwrap();
        assert_eq!(store.index(&scan(), |i| i < 1).len(), 1);
        assert_eq!(fs::read(&cache).unwrap(), old);
        assert_eq!(store.index(&scan(), |_| true).len(), 2);
        assert_eq!(read::<Index<Info>>(&cache).unwrap().entries.len(), 2);
        fs::write(&cache, b"corrupt").unwrap();
        assert_eq!(store.index(&updated, |_| true).len(), 3);
        assert_eq!(read::<Index<Info>>(&cache).unwrap().entries.len(), 2);
        fs::write(dir.join("A.JPG"), b"added").unwrap();
        assert_eq!(store.index(&updated, |_| true).len(), 3);
        assert_eq!(read::<Index<Info>>(&cache).unwrap().entries.len(), 3);
        fs::remove_dir_all(dir).unwrap();
    }
}
