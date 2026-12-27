#![windows_subsystem = "windows"]
mod app;
mod io_worker;
mod win;

fn main() {
    if let Err(e) = win::run() {
        win::message(None, &format!("Xuan 无法启动\n{e}"));
    }
}
