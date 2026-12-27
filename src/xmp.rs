//! Sidecars are only inspected on request. Never touch the photo, never
//! infer a decision from a JPEG header, and do not guess among equal stems.
mod xml;
use crate::{
    catalog::{Catalog, Photo},
    files::Progress,
    review::Mark,
    store::Snapshot,
    task::Control,
};
use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};
use windows::{
    Win32::{
        Security::Cryptography::{BCRYPT_SHA256_ALGORITHM, CryptHashCertificate2},
        Storage::FileSystem::{
            FILE_FLAG_OPEN_REPARSE_POINT, MoveFileW, REPLACE_FILE_FLAGS, ReplaceFileW,
        },
    },
    core::HSTRING,
};

const LIMIT: u64 = 2 * 1024 * 1024;
type Value = (Mark, u8);
type Digest = [u8; 32];
fn stamp(bytes: &[u8]) -> io::Result<Digest> {
    let mut hash = [0; 32];
    let mut len = 32;
    unsafe {
        CryptHashCertificate2(
            BCRYPT_SHA256_ALGORITHM,
            0,
            None,
            Some(bytes),
            Some(hash.as_mut_ptr()),
            &mut len,
        )
        .map_err(io::Error::other)?;
    }
    Ok(hash)
}
fn safe(photo: &Photo) -> io::Result<()> {
    for f in photo.files() {
        f.check_unchanged()?;
    }
    Ok(())
}

fn load(path: &Path) -> io::Result<Option<(String, bool)>> {
    let f = match OpenOptions::new()
        .read(true)
        .share_mode(1)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)
    {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        other => other?,
    };
    let m = f.metadata()?;
    if !m.is_file() || m.file_attributes() & 0x400 != 0 || m.len() > LIMIT {
        return Err(io::Error::other("不支持的 XMP 文件"));
    }
    let mut s = String::new();
    f.take(LIMIT + 1).read_to_string(&mut s)?;
    if s.len() as u64 > LIMIT {
        return Err(io::Error::other("XMP 过大"));
    }
    Ok(Some((s, m.permissions().readonly())))
}

pub struct Plan {
    pub examined: usize,
    pub skipped: usize,
    pub updates: usize,
    pub rejects: usize,
    pub changes: Vec<(usize, Mark, u8)>,
    items: Vec<Pending>,
    catalog: Arc<Catalog>,
}
struct Pending {
    id: usize,
    value: Value,
    before: Option<Digest>,
}

impl Plan {
    pub fn writes(&self) -> usize {
        self.items.len()
    }
    pub fn inspect(snap: Snapshot, ids: Vec<usize>, gate: &Control) -> Self {
        let mut plan = Self {
            examined: ids.len(),
            skipped: 0,
            updates: 0,
            rejects: 0,
            changes: vec![],
            items: vec![],
            catalog: snap.catalog,
        };
        let mut names = HashMap::<String, usize>::new();
        for p in &plan.catalog.photos {
            *names
                .entry(sidecar(p).to_string_lossy().to_lowercase())
                .or_default() += 1;
        }
        for id in ids {
            if !gate.ready() {
                break;
            }
            let photo = &plan.catalog.photos[id];
            let local = (snap.marks[id], snap.ratings[id]);
            let path = sidecar(photo);
            if names[&path.to_string_lossy().to_lowercase()] != 1 || safe(photo).is_err() {
                plan.skipped += 1;
                continue;
            }
            let export = local != (Mark::None, 0);
            match load(&path) {
                Ok(None) => {
                    if export {
                        plan.items.push(Pending {
                            id,
                            value: local,
                            before: None,
                        })
                    }
                }
                Ok(Some((src, readonly))) => {
                    let Some((incoming, patch)) = xml::parse(&src, local) else {
                        plan.skipped += 1;
                        continue;
                    };
                    if let Some((mark, stars)) = incoming
                        && (mark, stars) != local
                    {
                        if mark == Mark::Reject && local.0 != Mark::Reject {
                            plan.rejects += 1
                        }
                        plan.changes.push((id, mark, stars));
                    }
                    if export && patch.is_some() {
                        if readonly {
                            plan.skipped += 1;
                            continue;
                        }
                        let Ok(hash) = stamp(src.as_bytes()) else {
                            plan.skipped += 1;
                            continue;
                        };
                        plan.updates += 1;
                        plan.items.push(Pending {
                            id,
                            value: local,
                            before: Some(hash),
                        });
                    }
                }
                Err(_) => plan.skipped += 1,
            }
        }
        plan
    }

    pub fn save(self, progress: &Progress) -> String {
        let mut written = 0;
        let mut skipped = 0;
        for item in self.items {
            if progress.cancelled() {
                break;
            }
            if item.save(&self.catalog.photos[item.id]).is_ok() {
                written += 1;
            } else {
                skipped += 1;
            }
            progress.step();
        }
        let tail = if progress.cancelled() {
            " · 已停止"
        } else {
            ""
        };
        format!("已写入 {written} 份 XMP · 跳过 {skipped} 份{tail}")
    }
}
fn sidecar(p: &Photo) -> PathBuf {
    p.primary.path.with_extension("xmp")
}

impl Pending {
    fn save(&self, photo: &Photo) -> io::Result<()> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        safe(photo)?;
        let path = sidecar(photo);
        let conflict = || io::Error::other("XMP 已变化，已跳过");
        let out = match (load(&path)?, self.before) {
            (None, None) => xml::new(self.value),
            (Some((text, false)), Some(before)) if stamp(text.as_bytes())? == before => {
                xml::parse(&text, self.value)
                    .and_then(|(_, patch)| patch)
                    .ok_or_else(conflict)?
            }
            _ => return Err(conflict()),
        };
        if out.len() as u64 > LIMIT
            || !matches!(xml::parse(&out,self.value),Some((Some(v),None)) if v==self.value)
        {
            return Err(conflict());
        }
        let seq = NEXT.fetch_add(1, Ordering::Relaxed);
        let salt = format!("{}-{seq}", std::process::id());
        let tmp = path.with_extension(format!("xmp.xuan-{salt}.tmp"));
        let mut file = OpenOptions::new().create_new(true).write(true).open(&tmp)?;
        let result = (|| {
            file.write_all(out.as_bytes())?;
            file.sync_all()?;
            drop(file);
            safe(photo)?;
            let to = HSTRING::from(path.as_os_str());
            let from = HSTRING::from(tmp.as_os_str());
            if let Some(hash) = self.before {
                // Recheck after preparing the output too. Keep the previous
                // sidecar as an adjacent backup, including third-party edits.
                let Some((src, false)) = load(&path)? else {
                    return Err(conflict());
                };
                if stamp(src.as_bytes())? != hash {
                    return Err(conflict());
                }
                let backup = path.with_extension(format!("xmp.xuan-{salt}.bak"));
                if backup.try_exists()? {
                    return Err(conflict());
                }
                unsafe {
                    ReplaceFileW(
                        &to,
                        &from,
                        &HSTRING::from(backup.as_os_str()),
                        REPLACE_FILE_FLAGS(0),
                        None,
                        None,
                    )
                }
                .map_err(io::Error::other)?;
            } else {
                // MoveFileW refuses a destination created since confirmation.
                unsafe { MoveFileW(&from, &to) }.map_err(io::Error::other)?;
            }
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{store::Preferences, task::Task};
    use std::time::{Duration, SystemTime};
    fn inspect(catalog: &Arc<Catalog>, mark: Mark, rating: u8) -> Plan {
        let n = catalog.photos.len();
        let snap = Snapshot {
            catalog: Arc::clone(catalog),
            marks: vec![mark; n],
            ratings: vec![rating; n],
            current: Some(0),
            prefs: Preferences::default(),
        };
        let task = Task::spawn("xmp-test", move |gate| {
            Plan::inspect(snap, (0..n).collect(), gate)
        })
        .unwrap();
        loop {
            match task.poll() {
                Ok(p) => return p,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    std::thread::sleep(Duration::from_millis(2))
                }
                Err(e) => panic!("{e}"),
            }
        }
    }
    const THIRD: &str = r#"<?xpacket begin=""?><r:RDF xmlns:r="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
    <r:Description xmlns:a="http://ns.adobe.com/xap/1.0/" xmlns:edit="urn:edit" edit:Rating="blue &amp; red">
      <a:Rating>3</a:Rating><edit:Tone>无损</edit:Tone>
    </r:Description></r:RDF><?xpacket end="w"?>"#;
    #[test]
    fn preserve_namespace_aliases_elements_properties_and_packet() {
        let local = (Mark::Reject, 4);
        let (a, b) = xml::parse(THIRD, local).unwrap();
        assert_eq!(a, Some((Mark::Reject, 3)));
        let out = b.unwrap();
        assert!(out.contains("edit:Rating=\"blue &amp; red\""));
        assert!(out.contains("<a:Rating>-1</a:Rating><edit:Tone>无损</edit:Tone>"));
        assert_eq!(xml::parse(&out, local), Some((Some(local), None)));
        let r = THIRD.replace("end=\"w\"", "end=\"r\"");
        assert_eq!(
            xml::parse(&r, (Mark::None, 0)),
            Some((Some((Mark::None, 3)), None))
        );
        assert!(xml::parse(&THIRD.replace(">3<", ">8<"), local).is_none());
        assert!(
            xml::parse(
                &THIRD.replace("<a:Rating>", "<a:Rating>4</a:Rating><a:Rating>"),
                local
            )
            .is_none()
        );
        assert!(xml::parse("<!DOCTYPE bad><xml/>", local).is_none());
    }
    #[test]
    fn roundtrip_all_decisions_and_ratings() {
        for mark in [Mark::None, Mark::Pick, Mark::Reject] {
            for n in 0..=5 {
                let v = (mark, n);
                let packet = xml::new(v);
                assert_eq!(xml::parse(&packet, v), Some((Some(v), None)));
                let v2 = (Mark::None, 3);
                let (import, patch) = xml::parse(&packet, v2).unwrap();
                assert_eq!(import, Some(v));
                if let Some(out) = patch {
                    assert_eq!(xml::parse(&out, v2), Some((Some(v2), None)));
                }
            }
        }
    }
    #[test]
    fn paired_photos_change_once_and_never_overwrite_later_edits() {
        let dir = std::env::temp_dir().join(format!(
            "xuan-xmp-{}",
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("连拍.xmp");
        for file in ["连拍.NEF", "连拍.JPG"] {
            fs::write(dir.join(file), b"camera").unwrap();
        }
        let album = Arc::new(Catalog::read(&dir).unwrap());
        let plan = inspect(&album, Mark::Pick, 4);
        assert_eq!(plan.writes(), 1);
        let p = Progress::default();
        plan.save(&p);
        let readback = inspect(&album, Mark::None, 0);
        assert_eq!(readback.changes, vec![(0, Mark::Pick, 4)]);
        assert_eq!(readback.writes(), 0);
        let changed = inspect(&album, Mark::Reject, 5);
        fs::write(&path, THIRD).unwrap();
        changed.save(&p);
        assert_eq!(fs::read_to_string(&path).unwrap(), THIRD);
        let update = inspect(&album, Mark::Reject, 5);
        assert_eq!(update.updates, 1);
        update.save(&p);
        let readback = inspect(&album, Mark::None, 0);
        assert_eq!(readback.changes, vec![(0, Mark::Reject, 5)]);
        assert_eq!(readback.rejects, 1);
        assert!(
            fs::read_dir(&dir).unwrap().flatten().any(|e| e
                .path()
                .extension()
                .is_some_and(|s| s == "bak")
                && fs::read_to_string(e.path()).unwrap() == THIRD)
        );
        for file in ["连拍.NEF", "连拍.JPG"] {
            assert_eq!(fs::read(dir.join(file)).unwrap(), b"camera");
        }
        fs::write(dir.join("连拍.tif"), b"edit").unwrap();
        let album = Arc::new(Catalog::read(&dir).unwrap());
        assert_eq!(inspect(&album, Mark::Pick, 5).writes(), 0);
        fs::remove_dir_all(dir).unwrap();
    }
}
