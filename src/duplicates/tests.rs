use super::*;
use crate::{
    analysis::View,
    model::duplicates::{Decision, Duplicates, Overlay, Pane, page_range},
    review::{Filter, Mark, Review},
};
use std::{fs, path::PathBuf, sync::atomic::AtomicUsize};

struct Album(PathBuf);

impl Album {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "xuan-copies-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        for dir in ["a", "b", "c"] {
            fs::create_dir(path.join(dir)).unwrap()
        }
        Self(path)
    }
    fn write(&self, name: &str, data: &[u8]) {
        fs::write(self.0.join(name), data).unwrap()
    }
    fn catalog(&self) -> Catalog {
        let mut album = Catalog::default();
        for dir in ["a", "b", "c"] {
            album.append(Catalog::read(&self.0.join(dir)).unwrap());
        }
        album
    }
}
impl Drop for Album {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn detect(album: &Catalog) -> Report {
    let ids = (0..album.photos.len()).collect::<Vec<_>>();
    let progress = AtomicUsize::new(0);
    let report = scan(album, &ids, &Control::new(), &progress).unwrap();
    assert_eq!(progress.load(Ordering::Relaxed), ids.len());
    report
}

#[test]
fn exact_across_directories_and_names_checks_last_chunk_and_same_size_buckets() {
    let dir = Album::new();
    let mut p = vec![5; CHUNK * 2 + 17];
    dir.write("a/a.jpg", &p);
    dir.write("a/b.jpg", &p);
    dir.write("b/renamed.jpeg", &p);
    p[CHUNK + 1] = 6;
    dir.write("b/same-size.jpg", &p);
    dir.write("c/a.jpg", &p);
    dir.write("c/extra.jpg", b"unique");
    let report = detect(&dir.catalog());
    assert_eq!(report.groups, [vec![0, 1, 2], vec![3, 4]]);
    assert_eq!(report.skipped, 0);
    let mut p = vec![2; CHUNK + 1];
    dir.write("a/x.png", &p);
    p[CHUNK] = 3;
    dir.write("b/y.png", &p);
    assert_eq!(detect(&dir.catalog()).groups.len(), 2);
}

#[test]
fn raw_plus_jpg_is_one_indivisible_unit() {
    let dir = Album::new();
    for stem in ["a/a", "a/b", "a/c", "b/copy"] {
        dir.write(
            &format!("{stem}.arw"),
            if stem == "a/c" { b"rAw" } else { b"raw" },
        );
        dir.write(
            &format!("{stem}.jpg"),
            if stem == "a/b" { b"Jpg" } else { b"jpg" },
        );
    }
    dir.write("c/alone.arw", b"raw");
    dir.write("c/b.jpg", b"jpg");
    let catalog = dir.catalog();
    let report = detect(&catalog);
    assert_eq!(report.groups, [vec![0, 3]]);
    let mut d = Duplicates::default();
    let mut review = Review::new(vec![Mark::None; 6], 0);
    d.install(&catalog, &review, report);
    let t = d.totals(|_| true);
    assert_eq!((t.copies, t.files, t.size), (1, 2, 6));
    let pairs = d.plan(false);
    let gate = Control::new();
    let progress = AtomicUsize::new(0);
    verify(&catalog, &pairs, &gate, &progress).unwrap();
    let jpeg = dir.0.join("b/copy.jpg");
    let modified = fs::metadata(&jpeg).unwrap().modified().unwrap();
    dir.write("b/copy.jpg", b"jPg");
    File::options()
        .write(true)
        .open(&jpeg)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    assert!(verify(&catalog, &pairs, &gate, &progress).is_err());
    assert_eq!(review.rejects, 0);
    assert!(!d.commit(&mut review, &[(3, 0)], false));
    assert_eq!(review.rejects, 0);
}

#[test]
fn stale_or_missing_files_and_aliases_are_never_reported_as_extra_space() {
    let dir = Album::new();
    dir.write("a/a.jpg", b"same");
    fs::hard_link(dir.0.join("a/a.jpg"), dir.0.join("a/b.jpg")).unwrap();
    dir.write("a/c.jpg", b"same");
    dir.write("a/d.jpg", b"same");
    dir.write("a/e.jpg", b"same");
    let album = dir.catalog();
    fs::remove_file(dir.0.join("a/d.jpg")).unwrap();
    dir.write("a/e.jpg", b"replaced");
    let result = detect(&album);
    assert_eq!(result.groups, [vec![0, 2]]);
    assert_eq!(result.skipped, 3);
    let gate = Control::new();
    gate.cancellation().store(true, Ordering::Release);
    assert!(scan(&album, &[0, 2], &gate, &AtomicUsize::new(0)).is_err());
}

#[test]
fn folder_scope_protected_photos_and_undo_do_not_disturb_filtered_view() {
    let dir = Album::new();
    for prefix in ["a", "b", "c"] {
        dir.write(&format!("{prefix}/x.jpg"), b"first");
        dir.write(&format!("{prefix}/y.jpg"), b"second");
    }
    dir.write("c/z.jpg", b"first");
    let album = dir.catalog();
    let mut review = Review::new(
        vec![
            Mark::None,
            Mark::None,
            Mark::Pick,
            Mark::None,
            Mark::None,
            Mark::None,
            Mark::Reject,
        ],
        1,
    );
    review.restore_ratings(vec![0, 0, 0, 0, 5, 0, 0]);
    review.set_folder(Some((0, 0..2)));
    review.set_view(
        View::Copies,
        vec![false, true, false, false, false, false, false],
        None,
    );
    review.set_filter(Filter::Unmarked);
    let original = review.marks.clone();
    let mut d = Duplicates::default();
    d.enter(&album, &review);
    d.folders[0] = false;
    assert_eq!(
        d.candidates(&album, &review).collect::<Vec<_>>(),
        [2, 3, 4, 5]
    );
    d.folders[0] = true;
    let ids = d.candidates(&album, &review).collect::<Vec<_>>();
    let report = scan(&album, &ids, &Control::new(), &AtomicUsize::new(0)).unwrap();
    d.install(&album, &review, report);
    d.overlay = Overlay::Setup;
    d.folders[1] = false;
    d.cancel_overlay();
    assert_eq!(d.folders, [true, true, true]);
    assert_eq!(d.groups[0].protected, [2, 4]);
    d.prefer(&album, Some(2));
    d.groups[0].choose(0);
    assert_eq!(d.groups[0].keep, 2);
    assert_eq!(d.groups[1].keep, 5);
    d.pane = Pane::Bulk;
    for group in &mut d.groups {
        group.selected = true;
    }
    let plan = d.plan(true);
    assert_eq!(plan, [(2, 0), (5, 1), (5, 3)]);
    assert!(d.commit(&mut review, &plan, true));
    assert_eq!(d.pane, Pane::Complete);
    assert_eq!(
        review.marks,
        [
            Mark::Reject,
            Mark::Reject,
            Mark::Pick,
            Mark::Reject,
            Mark::None,
            Mark::None,
            Mark::Reject
        ]
    );
    assert_eq!((review.len(), review.rejects, review.picks), (0, 1, 0));
    assert_eq!(review.ratings[4], 5);
    d.undo(&mut review);
    assert_eq!(review.marks, original);
    assert_eq!(review.visible, [1]);
    assert_eq!((review.rejects, review.picks, review.unmarked()), (0, 0, 1));
    assert!(!review.undo());
    d.goto(0);
    d.skip(&review);
    assert_eq!(d.current, 1);
    d.undo(&mut review);
    assert_eq!(d.current, 0);
    assert!(d.commit(&mut review, &[(2, 0)], false));
    d.goto(0);
    d.reopen(&mut review);
    assert_eq!(review.marks, original);
    d.undo(&mut review);
    assert_eq!(d.groups[0].status, Decision::Applied);
    assert!(review.undo());
    d.enter(&album, &review);
    assert_eq!(d.overlay, Overlay::Setup);
    assert!(!d.ready);
    assert_eq!(page_range(8, 9, 3), 6..9);
    assert_eq!(page_range(5, 7, 5), 5..7);
}
