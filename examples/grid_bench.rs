//! Read-only grid benchmark. Measures the actual scheduler and WIC decodes;
//! no thumbnails are saved. The timer stops before Direct2D texture upload.
use std::{
    env,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};
use xuan::{
    catalog::Catalog,
    model::Model,
    review::{Mark, Review},
    store::Preferences,
};

fn stats(label: &str, samples: &mut [f64]) {
    samples.sort_by(f64::total_cmp);
    let n = samples.len();
    if n == 0 {
        println!("{label}: no decodable thumbnails");
        return;
    }
    let median = (samples[(n - 1) / 2] + samples[n / 2]) / 2.;
    let p95 = samples[(n * 95).div_ceil(100) - 1];
    println!(
        "{label}: n={n}, median={median:.2} ms, p95={p95:.2} ms, max={:.2} ms",
        samples[n - 1]
    );
}

fn main() {
    let mut args = env::args_os().skip(1);
    let folder = std::path::PathBuf::from(
        args.next()
            .expect("grid_bench <folder> [tile-width] [screens]"),
    );
    let width: f32 = args
        .next()
        .map(|a| a.to_string_lossy().parse().unwrap())
        .unwrap_or(360.);
    let screens: usize = args
        .next()
        .map(|a| a.to_string_lossy().parse().unwrap())
        .unwrap_or(30);
    assert!((136. ..=380.).contains(&width) && screens > 0);
    let mut scan = vec![];
    for _ in 0..15 {
        let timer = Instant::now();
        let catalog = Catalog::read(&folder).unwrap();
        scan.push(timer.elapsed().as_secs_f64() * 1e3);
        std::hint::black_box(catalog);
    }
    stats("Catalog scan and pairing", &mut scan);
    let catalog = Arc::new(Catalog::read(&folder).unwrap());
    let n = catalog.photos.len();
    assert!(n > 0);
    let (tx, rx) = mpsc::channel();
    let mut m = Model::new(
        Preferences {
            grid_width: width,
            ..Default::default()
        },
        move || {
            let _ = tx.send(());
        },
    );
    m.grid = true;
    m.resize(1460., 920., 2.);
    let review = Review::new(vec![Mark::None; n], 0);
    let mut first = Vec::new();
    let mut all = Vec::new();
    let mut initial = Vec::new();
    let mut tiles = Vec::new();
    let mut failures = std::collections::BTreeSet::new();
    let mut ready_count = 0;
    let mut uncached = 0;
    let begin = Instant::now();
    m.install(catalog, review, false);
    let first_grid = m.grid_layout();
    let stride_rows = (first_grid.view.h / first_grid.stride).ceil() as usize + 3;
    let rows = n.div_ceil(first_grid.cols);
    let screens = screens.min((rows / stride_rows).max(1));
    let level = m.grid_level();
    println!(
        "2920x1840, scale 200%, width={width}, cols={}, level={level:?}, screens={screens}",
        first_grid.cols
    );
    for page in 0..screens {
        let timer = if page == 0 {
            begin
        } else {
            // Advance far enough to skip all immediately prefetched rows.
            let pos = page * n / screens;
            let start = Instant::now();
            m.grid_offset = m.grid_layout().restore(pos, 0.);
            m.request(false);
            start
        };
        let mut got_first = false;
        let mut got_initial = false;
        let mut cold = std::collections::HashSet::new();
        let mut newly_visible = true;
        loop {
            let g = m.grid_layout();
            let level = m.grid_level();
            let visible = g
                .range(n)
                .filter(|&i| {
                    let cell = g.item(i);
                    cell.y < g.view.b() && cell.b() > g.view.y
                })
                .map(|i| m.key(m.review.visible[i], level))
                .collect::<Vec<_>>();
            assert!(!visible.is_empty());
            let ready = |m: &Model, k| {
                m.loader
                    .thumbnail(k)
                    .is_some_and(|(source, _)| source.level >= level)
            };
            if newly_visible {
                cold.extend(visible.iter().copied().filter(|&k| !ready(&m, k)));
                newly_visible = false;
            }
            let updates = m.loader.receive();
            m.learn_dimensions(&updates);
            let mut done = 0;
            let mut failed = 0;
            for &key in &visible {
                if ready(&m, key) {
                    done += 1;
                } else if m.loader.failed(key).is_some() {
                    failures.insert(key.id);
                    failed += 1;
                }
            }
            let elapsed = timer.elapsed().as_secs_f64() * 1e3;
            if !got_first && done > 0 {
                first.push(elapsed);
                got_first = true;
            }
            if done + failed == visible.len() {
                if !got_initial {
                    initial.push(elapsed);
                    got_initial = true;
                }
                // Include any new rows exposed by measured aspect ratios. This
                // isolates the work from the UI's 60 ms debounce timer.
                if m.settle_grid() {
                    newly_visible = true;
                    continue;
                }
                uncached += cold.len();
                tiles.push(done);
                ready_count += done;
                all.push(elapsed);
                break;
            }
            assert!(elapsed < 15000., "timeout after {done} tiles");
            let _ = rx.recv_timeout(Duration::from_millis(100));
        }
    }
    println!(
        "Tiles per screen {}..{}, total={ready_count}, not already cached={uncached}, first screen={:.2} ms, ending cache={:.1} MiB",
        tiles.iter().min().unwrap(),
        tiles.iter().max().unwrap(),
        all[0],
        m.loader.memory_bytes() as f64 / 1048576.
    );
    stats("First visible thumbnail ready", &mut first);
    stats("Initial layout resolved", &mut initial);
    stats("Final layout resolved", &mut all);
    if !failures.is_empty() {
        eprintln!("Undecodable thumbnail ids: {failures:?}");
    }
}
