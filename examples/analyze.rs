//! Read-only local assay. The output is aggregate and has no path, photo
//! name, timestamp, thumbnail, camera serial or per-image results.
use std::{
    env,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::TryRecvError,
    },
    thread,
    time::Duration,
};
use xuan::{
    analysis::{self, View},
    catalog::Catalog,
    task::Task,
};
fn main() {
    let folder = PathBuf::from(env::args_os().nth(1).expect("analyze FOLDER"));
    let album = Catalog::read(&folder).expect("read album");
    let n = album.photos.len();
    let done = Arc::new(AtomicUsize::new(0));
    let progress = done.clone();
    let job = Task::spawn("analysis-check", move |gate| {
        analysis::run(&album, gate, &progress)
    })
    .unwrap();
    let (report, info) = loop {
        match job.poll() {
            Ok(result) => break result.unwrap(),
            Err(TryRecvError::Empty) => thread::sleep(Duration::from_millis(60)),
            Err(TryRecvError::Disconnected) => panic!("analysis worker error"),
        }
    };
    assert_eq!(done.load(Ordering::Relaxed), n);
    let elapsed = report.elapsed.as_secs_f32();
    println!(
        "total={n} processed={} elapsed={elapsed:.2}s rate={:.1}/s subsecond={}",
        report.analysed(),
        n as f32 / elapsed,
        info.iter().filter(|i| i.millis.is_some()).count()
    );
    for view in [
        View::Bursts,
        View::Similar,
        View::Copies,
        View::Best,
        View::Soft,
        View::Eyes,
        View::Dark,
        View::Bright,
    ] {
        println!(
            "{view:?}={}",
            report.select(view, 0..n).iter().filter(|&&v| v).count()
        );
    }
    println!(
        "eye engine={} frames={}",
        report.eyes_available, report.portraits
    );
    let mut detail: Vec<_> = report
        .photos
        .iter()
        .flatten()
        .filter_map(|q| q.sharpness)
        .collect();
    detail.sort_unstable();
    println!(
        "sharpness unknown={} p05/25/50/75/95={:?}",
        n - detail.len(),
        [5, 25, 50, 75, 95].map(|p| detail.get(p * detail.len() / 100))
    );
}
