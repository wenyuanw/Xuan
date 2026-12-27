//! File operations only run after a concrete list of assets has been reviewed.
//! The recycle path has no remove_file fallback.
use crate::{catalog::Asset, decode::Apartment};
use std::{
    collections::{BTreeMap, HashSet},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};
use windows::{
    Win32::{
        Foundation::E_ABORT,
        Storage::FileSystem::{CopyFileW, GetDriveTypeW, GetVolumePathNameW},
        System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance},
        UI::Shell::*,
    },
    core::{Error, HRESULT, HSTRING, PCWSTR, Ref, Result as WinResult, implement},
};

#[derive(Clone, Default)]
pub struct Progress {
    pub done: Arc<AtomicUsize>,
    pub cancel: Arc<AtomicBool>,
}

impl Progress {
    pub fn current(&self) -> usize {
        self.done.load(Ordering::Relaxed)
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
    pub(crate) fn step(&self) {
        self.done.fetch_add(1, Ordering::Relaxed);
    }
}

#[derive(Debug, Default)]
pub struct Copied {
    pub copied: usize,
    pub skipped: usize,
    pub failed: usize,
    pub first_error: Option<String>,
}

// Never flatten two camera folders with identical filenames into one output.
fn output_dirs<'a>(files: &'a [Asset], folder: &Path) -> BTreeMap<&'a Path, PathBuf> {
    let mut out: BTreeMap<_, _> = files
        .iter()
        .filter_map(|f| f.path.parent())
        .map(|dir| (dir, folder.to_owned()))
        .collect();
    if out.len() > 1 {
        let mut names = HashSet::new();
        for (dir, dst) in &mut out {
            let base = dir.file_name().and_then(|s| s.to_str()).unwrap_or("Photos");
            let mut name = base.to_owned();
            for index in 2.. {
                if names.insert(name.to_lowercase()) {
                    break;
                }
                name = format!("{base} ({index})");
            }
            dst.push(name);
        }
    }
    out
}

pub fn export(files: &[Asset], folder: &Path, progress: &Progress) -> Copied {
    let mut report = Copied::default();
    let dirs = output_dirs(files, folder);
    let mut created = HashSet::new();
    for item in files {
        if progress.cancelled() {
            break;
        }
        let Some(name) = item.path.file_name() else {
            continue;
        };
        let root = item
            .path
            .parent()
            .and_then(|dir| dirs.get(dir))
            .map_or(folder, |p| p.as_path());
        let dest = root.join(name);
        let result = item.check_unchanged().and_then(|()| {
            if root != folder && !created.contains(root) {
                match std::fs::create_dir(root) {
                    Ok(()) => (),
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                        let meta = std::fs::symlink_metadata(root)?;
                        if !meta.is_dir() || meta.file_attributes() & 0x400 != 0 {
                            return Err(std::io::Error::other("导出子目录不可用或为链接"));
                        }
                    }
                    Err(e) => return Err(e),
                }
                created.insert(root);
            }
            let src = HSTRING::from(item.path.as_os_str());
            let dst = HSTRING::from(dest.as_os_str());
            // FailIfExists is atomic with creating the destination, so neither
            // another export nor another application can be overwritten.
            unsafe {
                CopyFileW(&src, &dst, true)
                    .map_err(|e| std::io::Error::from_raw_os_error(e.code().0 & 0xffff))
            }
        });
        match result {
            Ok(()) => report.copied += 1,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => report.skipped += 1,
            Err(e) => {
                report.failed += 1;
                report
                    .first_error
                    .get_or_insert_with(|| format!("{} · {e}", item.name()));
            }
        }
        progress.step();
    }
    report
}

#[implement(IFileOperationProgressSink)]
struct RecycleGuard {
    progress: Progress,
    blocked: Arc<AtomicBool>,
}

#[allow(non_snake_case)]
impl IFileOperationProgressSink_Impl for RecycleGuard_Impl {
    fn PreDeleteItem(&self, flags: u32, _: Ref<IShellItem>) -> WinResult<()> {
        // Shell can retry without recycling (unsupported volume, oversized
        // item, policy). Abort the entire operation before that first deletion.
        if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 {
            self.blocked.store(true, Ordering::Relaxed);
            return Err(Error::from_hresult(E_ABORT));
        }
        if self.progress.cancelled() {
            return Err(Error::from_hresult(E_ABORT));
        }
        Ok(())
    }
    fn PostDeleteItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        hr: HRESULT,
        _: Ref<IShellItem>,
    ) -> WinResult<()> {
        hr.ok()?;
        self.progress.step();
        Ok(())
    }
    fn StartOperations(&self) -> WinResult<()> {
        Ok(())
    }
    fn FinishOperations(&self, hr: HRESULT) -> WinResult<()> {
        hr.ok()
    }
    fn ResetTimer(&self) -> WinResult<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> WinResult<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> WinResult<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> WinResult<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> WinResult<()> {
        Ok(())
    }
    fn PostRenameItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> WinResult<()> {
        Ok(())
    }
    fn PreMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
    ) -> WinResult<()> {
        Ok(())
    }
    fn PostMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> WinResult<()> {
        Ok(())
    }
    fn PreCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
    ) -> WinResult<()> {
        Ok(())
    }
    fn PostCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> WinResult<()> {
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> WinResult<()> {
        Ok(())
    }
    fn PostNewItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> WinResult<()> {
        Ok(())
    }
}

pub fn recycle(files: &[Asset], progress: &Progress) -> Result<(), String> {
    if files.is_empty() {
        return Err("没有待删除的文件".to_owned());
    }
    let _com = Apartment::new(COINIT_APARTMENTTHREADED).map_err(|e| e.to_string())?;
    let mut sources = HashSet::new();
    let mut paths = HashSet::new();
    let mut volume = [0u16; 32768];
    // Preflight every directory before queuing even the first file. Any
    // unsupported volume, duplicate path or changed file stops this batch.
    for file in files {
        if progress.cancelled() {
            return Err("已取消".into());
        }
        let base = file.path.parent().ok_or("路径无效")?;
        if !base.is_absolute() || !paths.insert(&file.path) {
            return Err("路径无效或文件重复，请刷新后重试".to_owned());
        }
        if sources.insert(base) {
            unsafe {
                GetVolumePathNameW(&HSTRING::from(base.as_os_str()), &mut volume)
                    .map_err(|e| e.to_string())?;
                const DRIVE_FIXED: u32 = 3;
                if GetDriveTypeW(PCWSTR(volume.as_ptr())) != DRIVE_FIXED {
                    return Err("仅在支持回收站的本地固定磁盘上删除照片".to_owned());
                }
            }
        }
        file.check_unchanged().map_err(|e| e.to_string())?;
    }
    let blocked = Arc::new(AtomicBool::new(false));
    let guard: IFileOperationProgressSink = RecycleGuard {
        progress: progress.clone(),
        blocked: blocked.clone(),
    }
    .into();
    let perform = || -> WinResult<bool> {
        unsafe {
            let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
            op.SetOperationFlags(
                FOFX_RECYCLEONDELETE
                    | FOF_ALLOWUNDO
                    | FOFX_ADDUNDORECORD
                    | FOF_NOCONFIRMATION
                    | FOF_SILENT
                    | FOF_WANTNUKEWARNING
                    | FOF_NOERRORUI
                    | FOFX_EARLYFAILURE,
            )?;
            for file in files {
                let item: IShellItem =
                    SHCreateItemFromParsingName(&HSTRING::from(file.path.as_os_str()), None)?;
                op.DeleteItem(&item, &guard)?;
            }
            op.PerformOperations()?;
            Ok(op.GetAnyOperationsAborted()?.as_bool())
        }
    };
    let result = perform();
    if blocked.load(Ordering::Relaxed) {
        return Err("系统无法回收该文件，已阻止永久删除".to_owned());
    }
    if progress.cancelled() {
        return Err("已停止移入回收站".to_owned());
    }
    if result.map_err(|e| e.to_string())?
        || files.iter().any(|f| f.path.try_exists().unwrap_or(true))
    {
        return Err("部分文件未能移入回收站，请检查权限或关闭占用文件的程序".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    fn test_asset(label: &str) -> Asset {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("Xuan-{label}-{nonce}.jpg"));
        fs::File::create_new(&path).unwrap();
        fs::write(&path, b"Xuan temporary test data").unwrap();
        Asset::new(path.clone(), &fs::metadata(path).unwrap()).unwrap()
    }
    #[test]
    fn refuses_permanent_shell_fallback() {
        let blocked = Arc::new(AtomicBool::new(false));
        let guard: IFileOperationProgressSink = RecycleGuard {
            progress: Progress::default(),
            blocked: blocked.clone(),
        }
        .into();
        unsafe {
            assert!(guard.PreDeleteItem(0, None).is_err());
        }
        assert!(blocked.load(Ordering::Relaxed));
    }
    #[test]
    fn copy_never_replaces_existing_files() {
        let file = test_asset("source");
        let dest = file.path.with_extension("export");
        fs::create_dir(&dest).unwrap();
        let files = std::slice::from_ref(&file);
        assert_eq!(export(files, &dest, &Progress::default()).copied, 1);
        let copy = dest.join(file.name());
        fs::write(&copy, b"preserve me").unwrap();
        assert_eq!(export(files, &dest, &Progress::default()).skipped, 1);
        assert_eq!(fs::read(&copy).unwrap(), b"preserve me");
        fs::remove_file(copy).unwrap();
        fs::remove_dir(dest).unwrap();
        fs::remove_file(file.path).unwrap();
    }
    #[test]
    fn multi_folder_export_separates_duplicate_filenames() {
        let root = std::env::temp_dir().join(format!(
            "Xuan-export-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let out = root.join("out");
        fs::create_dir_all(&out).unwrap();
        let mut files = vec![];
        for label in ["A", "B"] {
            let dir = root.join(label).join("100CAMERA");
            fs::create_dir_all(&dir).unwrap();
            let path = dir.join("IMG_001.ARW");
            fs::write(&path, label).unwrap();
            files.push(Asset::new(path.clone(), &fs::metadata(path).unwrap()).unwrap());
        }
        let progress = Progress::default();
        assert_eq!(export(&files, &out, &progress).copied, 2);
        assert_eq!(progress.current(), 2);
        assert_eq!(fs::read(out.join("100CAMERA/IMG_001.ARW")).unwrap(), b"A");
        assert_eq!(
            fs::read(out.join("100CAMERA (2)/IMG_001.ARW")).unwrap(),
            b"B"
        );
        assert_eq!(export(&files, &out, &Progress::default()).skipped, 2);
        fs::write(&files[1].path, b"replacement").unwrap();
        assert!(recycle(&files, &Progress::default()).is_err());
        assert!(files.iter().all(|f| f.path.exists()));
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn changed_files_are_blocked_before_shell_operations() {
        let f = test_asset("changed");
        fs::write(&f.path, b"new").unwrap();
        assert!(recycle(std::slice::from_ref(&f), &Progress::default()).is_err());
        assert!(f.path.exists());
        fs::remove_file(f.path).unwrap();
    }
    #[test]
    #[ignore = "moves two newly created test fixtures into the local Windows recycle bin"]
    fn recycles_only_our_own_fixtures() {
        let files = [test_asset("recycle-check"), test_asset("recycle-check")];
        let progress = Progress::default();
        recycle(&files, &progress).unwrap();
        assert_eq!(progress.current(), 2);
        for f in files {
            assert!(!f.path.exists());
        }
    }
}
