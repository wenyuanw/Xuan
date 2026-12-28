//! Cancellable, low priority work. Jobs own their data and never touch a
//! window or a potentially newer album. Navigation wins over background IO.
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN,
};

pub struct Control {
    start: Instant,
    resume_ms: AtomicU64,
    cancelled: AtomicBool,
    paused: AtomicBool,
}
impl Control {
    pub(crate) fn new() -> Self {
        Self {
            start: Instant::now(),
            resume_ms: AtomicU64::new(0),
            cancelled: AtomicBool::new(false),
            paused: AtomicBool::new(false),
        }
    }
    pub fn ready(&self) -> bool {
        while !self.cancelled.load(Ordering::Acquire) {
            let ms = self.start.elapsed().as_millis() as u64;
            let wait = self.resume_ms.load(Ordering::Relaxed).saturating_sub(ms);
            if self.paused.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(60));
                continue;
            }
            if wait == 0 {
                return true;
            }
            thread::sleep(Duration::from_millis(wait.min(40)));
        }
        false
    }
    pub fn cancellation(&self) -> &AtomicBool {
        &self.cancelled
    }
    fn defer(&self) {
        self.resume_ms.store(
            self.start.elapsed().as_millis() as u64 + 250,
            Ordering::Relaxed,
        );
    }
}

pub struct Task<T> {
    control: Arc<Control>,
    receiver: Receiver<T>,
}
impl<T: Send + 'static> Task<T> {
    pub fn spawn(
        name: &str,
        work: impl FnOnce(&Control) -> T + Send + 'static,
    ) -> std::io::Result<Self> {
        let (tx, receiver) = mpsc::channel();
        let control = Arc::new(Control::new());
        let gate = control.clone();
        thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                unsafe {
                    let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN);
                }
                let _ = tx.send(work(&gate));
            })?;
        Ok(Self { control, receiver })
    }
    pub fn elapsed(&self) -> Duration {
        self.control.start.elapsed()
    }
    pub fn pause(&self, value: bool) {
        self.control.paused.store(value, Ordering::Relaxed);
    }
    pub fn defer(&self) {
        self.control.defer();
    }
    pub fn poll(&self) -> Result<T, TryRecvError> {
        self.receiver.try_recv()
    }
}
impl<T> Drop for Task<T> {
    fn drop(&mut self) {
        self.control.cancelled.store(true, Ordering::Release)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancelled_work_is_never_resumed() {
        let gate = Control::new();
        gate.defer();
        gate.cancelled.store(true, Ordering::Release);
        assert!(!gate.ready());
    }
}
