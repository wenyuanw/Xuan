//! Serializing scans, saves and confirmed file operations guarantees that a
//! refresh sees the last review decisions, even just after switching folders.
use std::{
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{self, Receiver, Sender},
    },
    thread::{self, JoinHandle},
};
use windows::Win32::Foundation::HWND;
use xuan::{
    catalog::{Asset, Catalog, Kind},
    files::{self, Progress},
    review::{Filter, Review},
    store::{Snapshot, Store},
};

pub struct Open {
    pub paths: Vec<PathBuf>,
    pub focus: Option<PathBuf>,
    pub after: Option<(Filter, usize, bool)>,
    pub within: Option<PathBuf>,
}

pub struct Album {
    pub save_enabled: bool,
    pub direct_photo: bool,
    pub refresh: bool,
    pub catalog: Arc<Catalog>,
    pub review: Review,
    pub jpg: bool,
    pub warning: Option<String>,
}

pub enum Job {
    Read(Open),
    CacheUsage(Arc<xuan::thumbnails::Thumbnails>),
    ClearCache(Arc<xuan::thumbnails::Thumbnails>),
    Save(Snapshot),
    Recycle(Vec<Asset>, Progress),
    Sidecars(xuan::xmp::Plan, Progress),
    Export(Vec<Asset>, PathBuf, Progress),
}

pub enum Event {
    Album(Result<Box<Album>, String>),
    SaveFailed(String),
    CacheUsage(Option<u64>),
    Cleared(String),
    Recycled(String),
    Exported(String),
}

pub struct Worker {
    sender: Option<Sender<Job>>,
    receiver: Receiver<Event>,
    handle: Option<JoinHandle<()>>,
}

impl Worker {
    pub fn new(store: Store, hwnd: HWND) -> Self {
        let (tx, rx) = mpsc::channel();
        let (result, receiver) = mpsc::channel();
        let window = hwnd.0 as usize;
        let handle = thread::Builder::new()
            .name("photo-io".into())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    let msg = match job {
                        Job::Save(snap) => {
                            if let Err(e) = store.save(&snap) {
                                Event::SaveFailed(format!("选片记录未能保存 · {e}"))
                            } else {
                                continue;
                            }
                        }
                        Job::CacheUsage(cache) => Event::CacheUsage(cache.usage().ok()),
                        Job::ClearCache(cache) => Event::Cleared(match cache.clear() {
                            Ok(n) => format!("已清理 {n} 个本机缩略图"),
                            Err(e) => format!("部分缩略图未能清理 · {e}"),
                        }),
                        Job::Read(req) => Event::Album(read_album(&store, req).map(Box::new)),
                        Job::Recycle(files, progress) => {
                            let outcome = files::recycle(&files, &progress);
                            let text = match outcome {
                                Ok(()) => format!("已将 {} 个文件移入回收站", files.len()),
                                Err(e) if progress.current() > 0 => {
                                    format!("已处理 {} 个文件 · {e}", progress.current())
                                }
                                Err(e) => format!("未能移入回收站 · {e}"),
                            };
                            Event::Recycled(text)
                        }
                        Job::Sidecars(plan, progress) => Event::Exported(plan.save(&progress)),
                        Job::Export(files, folder, progress) => {
                            let report = files::export(&files, &folder, &progress);
                            let mut text = format!("已复制 {} 个文件", report.copied);
                            if report.skipped > 0 {
                                text.push_str(&format!(" · 跳过 {} 个同名文件", report.skipped));
                            }
                            if report.failed > 0 {
                                text.push_str(&format!(
                                    " · {} 个失败 · {}",
                                    report.failed,
                                    report.first_error.unwrap_or_default()
                                ));
                            }
                            if progress.cancelled() {
                                text.push_str(" · 已停止");
                            }
                            Event::Exported(text)
                        }
                    };
                    if result.send(msg).is_err() {
                        break;
                    }
                    crate::win::wake(window, crate::win::WM_IO);
                }
            })
            .expect("could not start file worker");
        Self {
            sender: Some(tx),
            receiver,
            handle: Some(handle),
        }
    }
    pub fn send(&self, job: Job) {
        if let Some(tx) = self.sender.as_ref() {
            let _ = tx.send(job);
        }
    }
    pub fn event(&self) -> Option<Event> {
        self.receiver.try_recv().ok()
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.sender.take();
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn read_album(store: &Store, req: Open) -> Result<Album, String> {
    let mut focus = req.focus;
    let mut jpg = false;
    let mut direct_photo = false;
    let mut all = Catalog::default();
    let mut unique = std::collections::HashSet::new();
    let mut errors = Vec::new();
    for input in req.paths {
        let path = std::path::absolute(&input).map_err(|e| e.to_string())?;
        let dir = if path.is_file() {
            if Kind::of(&path).is_none() {
                errors.push(format!("不支持的文件 · {}", path.display()));
                continue;
            }
            if focus.is_none() {
                direct_photo = true;
                jpg = Kind::of(&path) == Some(Kind::Jpeg);
                focus = Some(path.clone());
            }
            path.parent().ok_or("无效路径")?.to_owned()
        } else {
            path
        };
        let key = dir.canonicalize().unwrap_or_else(|_| dir.clone());
        if !unique.insert(key.to_string_lossy().to_lowercase()) {
            continue;
        }
        match Catalog::read(&dir) {
            Ok(part) => all.append(part),
            Err(e) => errors.push(format!("无法打开 {} · {e}", dir.display())),
        }
    }
    if all.folders.is_empty() {
        return Err(errors
            .into_iter()
            .next()
            .unwrap_or_else(|| "请选择照片文件夹".to_owned()));
    }
    let catalog = Arc::new(all);
    let mut warning = None;
    let mut review = store
        .restore(&catalog, focus.as_deref())
        .unwrap_or_else(|e| {
            warning = Some(format!("无法载入选片记录 · {e}"));
            Review::new(vec![Default::default(); catalog.photos.len()], 0)
        });
    if let Some(path) = req.within
        && let Some((i, f)) = catalog
            .folders
            .iter()
            .enumerate()
            .find(|(_, f)| f.path == path)
    {
        review.set_folder(Some((i, f.range.clone())));
    }
    if let Some((filter, old_position, was_jpg)) = req.after {
        jpg = was_jpg;
        review.set_filter(filter);
        if focus
            .as_ref()
            .is_none_or(|name| catalog.locate(name).is_none())
        {
            review.goto(old_position);
        }
        if review.is_empty() && !catalog.photos.is_empty() {
            review.set_filter(Filter::All);
            review.goto(old_position);
        }
    }
    let save_enabled = warning.is_none();
    if !errors.is_empty() && warning.is_none() {
        warning = Some(format!("跳过 {} 个位置 · {}", errors.len(), errors[0]));
    }
    if catalog.skipped > 0 && warning.is_none() {
        warning = Some(format!("已跳过 {} 个无法读取或链接的项目", catalog.skipped));
    }
    Ok(Album {
        save_enabled,
        direct_photo,
        refresh: req.after.is_some(),
        catalog,
        review,
        jpg,
        warning,
    })
}
