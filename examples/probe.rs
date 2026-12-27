//! Read-only benchmark. Never creates application preferences or thumbnails.
use std::{env, path::PathBuf, time::Instant};
use xuan::{
    catalog::{Catalog, Kind},
    decode::{Decoder, Level, Source},
};
fn main() {
    let mut args = env::args_os().skip(1);
    let dir = PathBuf::from(
        args.next()
            .expect("probe <directory> [number of samples] [--verify] [--full]"),
    );
    let n = args
        .next()
        .and_then(|s| s.to_str()?.parse::<usize>().ok())
        .unwrap_or(12);
    let flags: Vec<_> = args.collect();
    let verify = flags.iter().any(|x| x == "--verify");
    let start = Instant::now();
    let catalog = Catalog::read(&dir).unwrap();
    let elapsed = start.elapsed();
    println!(
        "directory: {} groups, {} pairs, {} files, {} skipped, {:.2} ms",
        catalog.photos.len(),
        catalog.photos.iter().filter(|p| p.jpeg.is_some()).count(),
        catalog.photos.iter().flat_map(|p| p.files()).count(),
        catalog.skipped,
        elapsed.as_secs_f64() * 1e3
    );
    let start = Instant::now();
    let mut decoder = Decoder::new().unwrap();
    println!("WIC and COM {:.1} ms", start.elapsed().as_secs_f64() * 1e3);
    let raws: Vec<_> = catalog
        .photos
        .iter()
        .filter(|p| p.primary.kind == Kind::Arw)
        .collect();
    if flags.iter().any(|x| x == "--sensor") {
        let mut timings = vec![];
        let count = n.min(raws.len());
        let mut failed = 0;
        let mut fallback = 0;
        let mut start = Instant::now();
        for i in 0..count {
            let p = raws[i * raws.len() / count];
            let t = Instant::now();
            match decoder.load(&p.primary, Level::Sensor) {
                Ok(f) if f.source == Source::Sensor => {
                    let ms = t.elapsed().as_secs_f64() * 1e3;
                    if timings.is_empty() {
                        println!("14-bit sensor {}x{}, {ms:.1} ms", f.width, f.height);
                    }
                    assert_eq!(f.pixels.len(), f.width as usize * f.height as usize * 4);
                    assert!(
                        f.pixels
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .step_by(8191)
                            .all(|p| p[3] == 255)
                    );
                    timings.push(ms);
                }
                Ok(_) => fallback += 1,
                Err(_) => failed += 1,
            }
            if start.elapsed().as_secs() >= 45 {
                println!("checked {}/{} images", i + 1, count);
                start = Instant::now();
            }
        }
        timings.sort_by(f64::total_cmp);
        println!(
            "sensor: {}/{} native, {} system fallback, {} failed",
            timings.len(),
            count,
            fallback,
            failed
        );
        if !timings.is_empty() {
            let n = timings.len();
            let p = |q: usize| timings[(q * n).div_ceil(100) - 1];
            println!(
                "sensor ms: median {:.2}, p95 {:.2}, max {:.2}",
                (timings[(n - 1) / 2] + timings[n / 2]) / 2.,
                p(95),
                p(100)
            );
        }
        assert_eq!(failed, 0);
        return;
    }
    for level in [
        Level::Fast,
        Level::Strip,
        Level::Grid,
        Level::GridFine,
        Level::Fit,
        Level::Full,
    ] {
        let mut timings = vec![];
        for i in 0..n.min(raws.len()) {
            let p = raws[i * raws.len() / n.min(raws.len())];
            let t = Instant::now();
            let f = decoder.load(&p.primary, level).unwrap();
            let ms = t.elapsed().as_secs_f64() * 1000.;
            if i == 0 {
                println!(
                    "{level:?} {}x{} {:?} from {:?} {:.1} ms, alpha {}",
                    f.width, f.height, f.source, f.preview_size, ms, f.pixels[3]
                );
                if level == Level::Fast {
                    println!("sample: {:?}", f.info);
                }
            }
            timings.push(ms);
        }
        if !timings.is_empty() {
            timings.sort_by(f64::total_cmp);
            println!(
                "{level:?} {} samples: median {:.2} ms, p95 {:.2} ms",
                timings.len(),
                (timings[(timings.len() - 1) / 2] + timings[timings.len() / 2]) / 2.,
                timings[(timings.len() * 95).div_ceil(100) - 1]
            );
        }
    }
    for file in catalog
        .photos
        .iter()
        .flat_map(|p| p.files())
        .filter(|a| a.kind == Kind::Dng || a.len == 0)
        .chain(
            catalog
                .photos
                .iter()
                .flat_map(|p| p.files())
                .filter(|f| f.kind == Kind::Jpeg && f.len > 0)
                .take(1),
        )
    {
        let start = Instant::now();
        match decoder.load(file, Level::Fit) {
            Ok(f) => println!(
                "{} {:?} {}x{} {:?}, {:.1} ms",
                file.name(),
                f.source,
                f.width,
                f.height,
                f.info,
                start.elapsed().as_secs_f64() * 1e3
            ),
            Err(e) => println!("{}: {e}", file.name()),
        }
    }
    if flags.iter().any(|x| x == "--raw") {
        for p in raws
            .iter()
            .take(2)
            .chain(raws.iter().filter(|p| p.jpeg.is_none()).take(1))
        {
            let t = Instant::now();
            let f = decoder.load(&p.primary, Level::SystemRaw).unwrap();
            let sample: Vec<_> = f.pixels.as_chunks::<4>().0.iter().step_by(8191).collect();
            let mean = sample.iter().map(|p| p[1] as usize).sum::<usize>() / sample.len();
            println!(
                "{} WIC sensor view {}x{}, sampled G={mean}, {:.0} ms",
                p.primary.name(),
                f.width,
                f.height,
                t.elapsed().as_secs_f64() * 1000.
            );
            assert!(mean > 0 && mean < 255);
        }
    }
    if flags.iter().any(|x| x == "--full") {
        let mut sizes = std::collections::BTreeMap::new();
        let mut failures = 0;
        let mut native = 0;
        let started = Instant::now();
        for (i, p) in raws.iter().enumerate() {
            let a = &p.primary;
            match decoder.load(a, Level::Full) {
                Ok(f) => {
                    *sizes.entry((f.width, f.height)).or_insert(0usize) += 1;
                    if f.source != Source::Embedded {
                        native += 1;
                    }
                    if (f.width, f.height) != (f.info.width, f.info.height) {
                        println!(
                            "size mismatch {} {}x{} vs {}x{}",
                            a.name(),
                            f.width,
                            f.height,
                            f.info.width,
                            f.info.height
                        );
                    }
                }
                Err(e) => {
                    failures += 1;
                    println!("Failure: {} {e}", a.name());
                }
            }
            if (i + 1) % 250 == 0 {
                println!(
                    "{}/{} ARW files verified, {:.1}s",
                    i + 1,
                    raws.len(),
                    started.elapsed().as_secs_f64()
                );
            }
        }
        println!(
            "Full ARW decoding: {} files, {sizes:?}, {native} native fallbacks, {failures} failed, {:.1}s",
            raws.len(),
            started.elapsed().as_secs_f64()
        );
        assert_eq!(failures, 0);
    }
    if verify {
        let mut ok = 0;
        let mut failed = 0;
        let mut portrait = 0;
        let mut adobe = 0;
        let mut standalone = 0;
        let mut fallbacks = 0;
        let mut full_res = 0;
        let t = Instant::now();
        for p in &catalog.photos {
            let a = &p.primary;
            if a.kind == Kind::Arw {
                let mut file = std::fs::File::open(&a.path).unwrap();
                let idx = xuan::metadata::Index::read(&mut file, a, &mut vec![]).unwrap();
                if let Some(large) = idx.pick(true)
                    && large.width >= idx.info.width
                    && large.width >= 4000
                {
                    full_res += 1;
                }
            }
            match decoder.load(a, Level::Fast) {
                Ok(f) => {
                    ok += 1;
                    if a.kind == Kind::Arw && p.jpeg.is_none() {
                        standalone += 1;
                    }
                    if a.kind.raw() && f.source != Source::Embedded {
                        fallbacks += 1;
                    }
                    if f.oriented().0 < f.oriented().1 {
                        portrait += 1;
                    }
                    if f.info.adobe_rgb {
                        adobe += 1;
                    }
                }
                Err(e) => {
                    failed += 1;
                    println!("{}: {}", a.name(), e);
                }
            }
        }
        println!(
            "Verified {ok} primary previews, {failed} unreadable, {standalone} standalone ARWs, {portrait} portrait, {adobe} Adobe RGB, {fallbacks} WIC RAW fallbacks, {full_res} full-size ARW entries. {:.2} s",
            t.elapsed().as_secs_f64()
        );
    }
}
