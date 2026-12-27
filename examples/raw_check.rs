//! Read-only camera compatibility probe. Print extension, dimensions and
//! selected decoder only. No filenames, folders, thumbnails or EXIF are logged.
use std::{env, path::PathBuf};
use xuan::{
    catalog::Catalog,
    decode::{Decoder, Level},
};
fn main() {
    let dir = PathBuf::from(
        env::args_os()
            .nth(1)
            .expect("raw_check FOLDER [--sensor] [--system]"),
    );
    let mut levels = vec![Level::Fast, Level::Full];
    if env::args_os().any(|arg| arg == "--sensor") {
        levels.push(Level::Sensor)
    }
    if env::args_os().any(|arg| arg == "--system") {
        levels.push(Level::SystemRaw)
    }
    let catalog = Catalog::read(&dir).expect("read test folder");
    let mut decoder = Decoder::new().unwrap();
    let mut total = 0;
    let mut failed = 0;
    for photo in &catalog.photos {
        if !photo.primary.kind.raw() {
            continue;
        }
        print!(
            "{} ({:.1} MiB)",
            photo.primary.ext(),
            photo.primary.len as f64 / 1048576.
        );
        for &level in &levels {
            total += 1;
            let start = std::time::Instant::now();
            match decoder.load(&photo.primary, level) {
                Ok(f) => {
                    let (w, h) = f.oriented();
                    print!(
                        " {level:?}={:?} {w}x{h} {}ms",
                        f.source,
                        start.elapsed().as_millis()
                    );
                    if w.max(h) < 480 {
                        failed += 1;
                    }
                }
                Err(_) => {
                    failed += 1;
                    print!(" {level:?}=unavailable");
                }
            }
        }
        println!();
    }
    println!("{} of {total} usable", total - failed);
    if failed != 0 || total == 0 {
        std::process::exit(1)
    }
}
