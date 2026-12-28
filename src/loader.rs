//! A replaceable queue, not a FIFO backlog: fast scrubbing abandons obsolete
//! work. COM decoders never enter the window thread or its message pump.
use crate::{
    catalog::{Kind, Photo},
    decode::{Decoder, Frame, Level, ReadPolicy, Screen},
};
use std::{
    cell::Cell,
    collections::{HashMap, HashSet, VecDeque},
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub epoch: u64,
    pub id: usize,
    pub jpg: bool,
    pub level: Level,
}

impl Key {
    pub fn at(self, level: Level) -> Self {
        Self { level, ..self }
    }
    pub fn thumb(self, level: Level) -> Self {
        Self {
            level,
            jpg: false,
            ..self
        }
    }
    pub fn is_thumb(self) -> bool {
        self.level < Level::Fast
    }
}

#[derive(Clone)]
pub struct Work {
    pub key: Key,
    pub photo: Arc<Photo>,
    pub(crate) screen: Option<Arc<Screen>>,
}

pub type Loaded = Result<Frame, String>;

#[cfg(feature = "disk-bench")]
pub static STALL_TEST: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct Queue {
    stop: bool,
    todo: VecDeque<Work>,
    nearby: VecDeque<Work>,
    idle: VecDeque<(Work, crate::thumbnails::Ticket)>,
    idle_after: Option<Instant>,
    ahead: VecDeque<(Arc<Screen>, Arc<Photo>)>,
    reading: Vec<Arc<Screen>>,
    active: HashSet<Key>,
    sensor: Option<(Key, Arc<AtomicBool>)>,
}

#[derive(Default)]
struct Shared {
    queue: Mutex<Queue>,
    disk: ReadPolicy,
    grid: AtomicBool,
    thumbs: std::sync::OnceLock<Arc<crate::thumbnails::Thumbnails>>,
    wake: Condvar,
}

struct Pool {
    shared: Arc<Shared>,
    rx: Receiver<(Key, Loaded)>,
}

impl Pool {
    fn start(wakeup: impl Fn() + Send + Sync + 'static) -> Self {
        let shared = Arc::new(Shared::default());
        let (tx, rx) = mpsc::sync_channel(6);
        let wakeup = Arc::new(wakeup);
        let count = thread::available_parallelism().map_or(3, |n| (n.get() / 2).clamp(2, 4));
        for i in 0..count {
            let shared = shared.clone();
            let tx = tx.clone();
            let wakeup = wakeup.clone();
            thread::Builder::new()
                .name(format!("wic-{i}"))
                .spawn(move || {
                    let mut decoder = Decoder::new().map_err(|e| e.to_string());
                    loop {
                        let (work, cancel) = {
                            let mut q = shared.queue.lock().unwrap();
                            loop {
                                if q.stop {
                                    return;
                                }
                                if q.active.is_empty() && q.todo.is_empty() && !q.nearby.is_empty()
                                {
                                    q.todo = std::mem::take(&mut q.nearby);
                                    shared.wake.notify_all();
                                }
                                // Keep a worker free for browsing while a large
                                // sensor conversion is running in the RAW codec.
                                let raw_active = q.active.iter().any(|k| k.level.is_raw());
                                if let Some(j) = q
                                    .todo
                                    .iter()
                                    .position(|w| !raw_active || !w.key.level.is_raw())
                                    && let Some(work) = q.todo.remove(j)
                                {
                                    q.active.insert(work.key);
                                    let cancel = (work.key.level == Level::Sensor).then(|| {
                                        let cancel = Arc::new(AtomicBool::new(false));
                                        q.sensor = Some((work.key, cancel.clone()));
                                        cancel
                                    });
                                    break (work, cancel);
                                }
                                // Overlap two small reads on slow storage. Leave
                                // one worker free to serve a newly visible image.
                                if q.reading.len() < (count - 1).min(2)
                                    && let Some((screen, photo)) = q.ahead.pop_front()
                                {
                                    if screen.ready()
                                        || q.reading.iter().any(|s| Arc::ptr_eq(s, &screen))
                                    {
                                        continue;
                                    }
                                    q.reading.push(screen.clone());
                                    drop(q);
                                    screen.prepare(&photo.primary, &shared.disk);
                                    q = shared.queue.lock().unwrap();
                                    q.reading.retain(|s| !Arc::ptr_eq(s, &screen));
                                    continue;
                                }
                                // One decoder at most, only once the viewport has
                                // settled. Replacing the queue cancels all but one
                                // in-flight read. Idle pixels never enter the RAM LRU.
                                if i == 0
                                    && q.active.is_empty()
                                    && q.reading.is_empty()
                                    && !q.idle.is_empty()
                                    && let Some(deadline) = q.idle_after
                                {
                                    if let Some(wait) =
                                        deadline.checked_duration_since(Instant::now())
                                    {
                                        q = shared.wake.wait_timeout(q, wait).unwrap().0;
                                        continue;
                                    }
                                    let (work, ticket) = q.idle.pop_front().unwrap();
                                    drop(q);
                                    if let (Ok(d), Some(cache)) =
                                        (&mut decoder, shared.thumbs.get())
                                        && cache.missing(ticket)
                                        && let Ok(frame) =
                                            d.decode(&work.photo, false, work.key.level)
                                    {
                                        cache.enqueue(ticket, &frame);
                                    }
                                    q = shared.queue.lock().unwrap();
                                    continue;
                                }
                                q = shared.wake.wait(q).unwrap();
                            }
                        };
                        let key = work.key;
                        // Instrumented builds can hold a single preview long
                        // enough to exhaust a six-frame lead at 12 Hz.
                        #[cfg(feature = "disk-bench")]
                        if key.id == 12
                            && key.level == Level::Fast
                            && std::env::var_os("XUAN_STALL_TEST").is_some()
                            && !STALL_TEST.swap(true, Ordering::Relaxed)
                        {
                            thread::sleep(std::time::Duration::from_millis(1050));
                        }
                        let result = match (&mut decoder, cancel.as_deref()) {
                            (Ok(d), Some(token)) => {
                                d.load_until(&work.photo.primary, key.level, token)
                            }
                            (Ok(d), None)
                                if key.is_thumb() && shared.grid.load(Ordering::Relaxed) =>
                            {
                                let slot = shared.thumbs.get().and_then(|cache| {
                                    cache
                                        .ticket(&work.photo, key.level)
                                        .map(|ticket| (cache, ticket))
                                });
                                if let Some(frame) =
                                    slot.and_then(|(cache, ticket)| cache.get(d, ticket))
                                {
                                    Ok(frame)
                                } else {
                                    let frame = d.decode(&work.photo, false, key.level);
                                    if let (Some((cache, ticket)), Ok(thumb)) = (slot, &frame) {
                                        cache.enqueue(ticket, thumb);
                                    }
                                    frame
                                }
                            }
                            (Ok(d), None) => match work.screen.as_ref().and_then(|s| {
                                s.decode(d, &work.photo.primary, key.level, &shared.disk)
                            }) {
                                Some(frame) => Ok(frame),
                                None => d.decode(&work.photo, key.jpg, key.level),
                            },
                            (Err(e), _) => Err(e.clone()),
                        };
                        if let Some(cancel) = cancel {
                            let mut q = shared.queue.lock().unwrap();
                            q.sensor = None;
                            if cancel.load(Ordering::Relaxed) {
                                // A cancelled attempt never becomes an error
                                // cache entry, even if R was pressed again.
                                q.active.remove(&key);
                                drop(q);
                                shared.wake.notify_all();
                                continue;
                            }
                        }
                        if tx.send((key, result)).is_err() {
                            break;
                        }
                        wakeup();
                    }
                })
                .expect("could not start WIC worker");
        }
        Self { shared, rx }
    }

    fn schedule(&self, work: Vec<Work>, ahead: VecDeque<(Arc<Screen>, Arc<Photo>)>) {
        let mut q = self.shared.queue.lock().unwrap();
        q.todo.clear();
        q.nearby.clear();
        q.idle.clear();
        q.idle_after = None;
        q.ahead = ahead;
        let cancelled = q.sensor.as_ref().and_then(|(k, cancel)| {
            if !work.iter().any(|w| w.key == *k) {
                cancel.store(true, Ordering::Relaxed);
            }
            cancel.load(Ordering::Relaxed).then_some(*k)
        });
        let mut seen = HashSet::with_capacity(work.len());
        for w in work {
            if (!q.active.contains(&w.key) || cancelled == Some(w.key)) && seen.insert(w.key) {
                q.todo.push_back(w);
            }
        }
        let have_work = !q.todo.is_empty() || !q.ahead.is_empty();
        drop(q);
        if have_work {
            self.shared.wake.notify_all();
        }
    }

    fn drain(&self) -> Vec<(Key, Loaded)> {
        let ready: Vec<_> = self.rx.try_iter().collect();
        if !ready.is_empty() {
            let mut q = self.shared.queue.lock().unwrap();
            for (key, _) in &ready {
                q.active.remove(key);
            }
            if !q.todo.is_empty() || !q.nearby.is_empty() || !q.idle.is_empty() {
                self.shared.wake.notify_all();
            }
        }
        ready
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        let mut q = self.shared.queue.lock().unwrap();
        q.stop = true;
        if let Some((_, cancel)) = &q.sensor {
            cancel.store(true, Ordering::Relaxed);
        }
        drop(q);
        self.shared.wake.notify_all();
    }
}

struct Entry {
    result: Loaded,
    stamp: Cell<u64>,
    bytes: usize,
}
#[derive(Default)]
struct Cache {
    items: HashMap<Key, Entry>,
    clock: Cell<u64>,
    used: [usize; 4],
    single: bool,
    reference: Option<Key>,
    next: Option<Key>,
}

const MB: usize = 1024 * 1024;
const SCREEN_SLOTS: usize = 80;
const CAP: [usize; 4] = [68 * MB, 76 * MB, 52 * MB, 116 * MB];
fn bucket(level: Level) -> usize {
    match level {
        Level::Strip | Level::Grid | Level::GridFine => 0,
        Level::Fast => 1,
        Level::Fit => 2,
        Level::Full | Level::Sensor | Level::SystemRaw => 3,
    }
}

impl Cache {
    fn tick(&self) -> u64 {
        let next = self.clock.get().wrapping_add(1);
        self.clock.set(next);
        next
    }

    fn set_view(&mut self, current: Option<Key>, grid: bool, sensor: Option<Level>) {
        // A complete contact sheet deserves more space than a one-row strip.
        // Trim once at the transition, before constructing the next work list.
        if !grid && !self.single && self.used[0] > 12 * MB {
            let mut thumbs: Vec<_> = self
                .items
                .iter()
                .filter(|(k, _)| k.is_thumb())
                .map(|(k, e)| (e.stamp.get(), *k))
                .collect();
            thumbs.sort_unstable_by_key(|x| x.0);
            for (_, key) in thumbs {
                if self.used[0] <= 12 * MB {
                    break;
                }
                self.used[0] -= self.items.remove(&key).unwrap().bytes;
            }
        }
        self.single = !grid;
        self.items.retain(|key, e| {
            let same = Some(key.at(Level::Fast)) == current;
            let pinned = Some(key.at(Level::Fast)) == self.reference;
            let keep = match key.level {
                Level::Full => !grid && ((same && sensor.is_none()) || pinned),
                Level::Sensor | Level::SystemRaw => same && !grid && sensor == Some(key.level),
                Level::Fit => !grid && (same || pinned),
                Level::Fast if grid => same,
                _ => true,
            };
            if !keep {
                self.used[bucket(key.level)] -= e.bytes;
            }
            keep
        });
    }

    fn put(&mut self, key: Key, result: Loaded) {
        let class = bucket(key.level);
        let bytes = result.as_ref().map_or(128 * 1024, |v| v.size());
        if let Some(old) = self.items.remove(&key) {
            self.used[class] -= old.bytes;
        }
        let limit = match class {
            0 if self.single => 12 * MB,
            // Only two live views can keep fitted or full-size surfaces.
            2 | 3 if self.reference.is_some() => 2 * CAP[class],
            _ => CAP[class],
        };
        while self.used[class] + bytes > limit {
            let cold = self
                .items
                .iter()
                .filter(|(k, _)| {
                    bucket(k.level) == class
                        && Some(**k) != self.reference
                        && Some(**k) != self.next
                })
                .min_by_key(|(_, e)| e.stamp.get())
                .map(|(k, _)| *k);
            let Some(victim) = cold else {
                break;
            };
            self.used[class] -= self.items.remove(&victim).unwrap().bytes;
        }
        self.used[class] += bytes;
        self.items.insert(
            key,
            Entry {
                result,
                stamp: Cell::new(self.tick()),
                bytes,
            },
        );
    }

    fn get(&self, key: Key) -> Option<&Loaded> {
        let item = self.items.get(&key)?;
        item.stamp.set(self.tick());
        Some(&item.result)
    }
}

pub struct Loader {
    pool: Pool,
    cache: Cache,
    epoch: u64,
    wanted: HashSet<Key>,
    screens: HashMap<Key, Arc<Screen>>,
}

impl Loader {
    pub fn new(wakeup: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            pool: Pool::start(wakeup),
            cache: Cache::default(),
            epoch: 0,
            wanted: HashSet::new(),
            screens: HashMap::new(),
        }
    }
    pub fn set_thumbnails(&self, cache: crate::thumbnails::Thumbnails) {
        let _ = self.pool.shared.thumbs.set(Arc::new(cache));
    }
    pub fn thumbnails(&self) -> Option<&Arc<crate::thumbnails::Thumbnails>> {
        self.pool.shared.thumbs.get()
    }
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
    pub fn reset(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.pool.shared.disk.sustained(false);
        self.pool.schedule(Vec::new(), VecDeque::new());
        self.screens.clear();
        self.wanted.clear();
        self.cache = Cache::default();
    }
    pub fn pin_next(&mut self, key: Option<Key>) {
        self.cache.next = key;
    }
    pub fn pin_reference(&mut self, key: Option<Key>) {
        self.cache.reference = key;
    }
    pub fn set_view(&mut self, current: Option<Key>, grid: bool, sensor: Option<Level>) {
        self.pool.shared.grid.store(grid, Ordering::Relaxed);
        self.cache.set_view(current, grid, sensor);
    }
    pub(crate) fn request_grid(&mut self, visible: Vec<Work>, nearby: Vec<Work>, idle: Vec<Work>) {
        self.request(visible, Vec::new(), Vec::new(), false);
        let shared = &self.pool.shared;
        let mut q = shared.queue.lock().unwrap();
        for w in nearby {
            if self.wanted.insert(w.key)
                && !self.cache.items.contains_key(&w.key)
                && !q.active.contains(&w.key)
            {
                q.nearby.push_back(w);
            }
        }
        if let Some(cache) = shared.thumbs.get() {
            for w in idle {
                if !self.cache.items.contains_key(&w.key)
                    && let Some(ticket) = cache.ticket(&w.photo, w.key.level)
                {
                    q.idle.push_back((w, ticket));
                }
            }
            q.idle_after = Some(Instant::now() + Duration::from_millis(350));
        }
        drop(q);
        shared.wake.notify_all();
    }

    pub fn request(
        &mut self,
        mut plan: Vec<Work>,
        keep: Vec<Key>,
        ahead: Vec<(Key, Arc<Photo>)>,
        rapid: bool,
    ) {
        self.pool.shared.disk.sustained(rapid);
        self.wanted.clear();
        plan.retain(|w| self.wanted.insert(w.key) && self.cache.get(w.key).is_none());
        let future: HashSet<_> = keep
            .into_iter()
            .chain(ahead.iter().map(|(key, _)| *key))
            .collect();
        self.screens.retain(|key, _| {
            self.wanted.contains(key)
                || self.wanted.contains(&key.at(Level::Strip))
                || future.contains(key)
        });
        // Encoded data has a separate hard limit of 80 × 768 KiB. It is
        // never counted against decoded frame space or persisted to disk.
        let mut screen_for = |key: Key| {
            if self.screens.len() >= SCREEN_SLOTS && !self.screens.contains_key(&key) {
                return None;
            }
            Some(self.screens.entry(key).or_default().clone())
        };
        if self.cache.single {
            for w in &mut plan {
                if !w.key.jpg
                    && matches!(w.key.level, Level::Fast | Level::Strip)
                    && w.photo.primary.kind == Kind::Arw
                {
                    w.screen = screen_for(w.key.at(Level::Fast));
                }
            }
        }
        let mut reads = VecDeque::new();
        for (key, photo) in ahead {
            if !self.wanted.contains(&key)
                && (!self.wanted.contains(&key.at(Level::Strip))
                    || self.cache.items.contains_key(&key.at(Level::Strip)))
                && let Some(screen) = screen_for(key)
                && !screen.ready()
            {
                reads.push_back((screen, photo));
            }
        }
        self.pool.schedule(plan, reads);
    }
    pub fn receive(&mut self) -> Vec<Key> {
        let mut ready = Vec::new();
        for (key, result) in self.pool.drain() {
            if key.epoch == self.epoch && self.wanted.contains(&key) {
                self.cache.put(key, result);
                ready.push(key);
            }
        }
        ready
    }
    pub fn screen_ready(&self, key: Key) -> bool {
        self.screens.get(&key).is_some_and(|s| s.ready())
    }
    pub fn cached(&self, key: Key) -> bool {
        self.cache.items.contains_key(&key)
    }
    pub fn failed(&self, key: Key) -> Option<&str> {
        self.cache.get(key)?.as_ref().err().map(String::as_str)
    }
    pub fn get(&self, key: Key) -> Option<&Frame> {
        self.cache.get(key)?.as_ref().ok()
    }
    pub fn best(&self, key: Key) -> Option<(Key, &Frame)> {
        // Never present the RAW preview as a zoomed high-resolution JPEG.
        for level in [
            Level::Full,
            Level::Fit,
            Level::Fast,
            Level::GridFine,
            Level::Grid,
            Level::Strip,
        ] {
            if key.jpg && level < Level::Fast {
                break;
            }
            let k = key.at(level);
            if let Some(f) = self.get(k) {
                return Some((k, f));
            }
        }
        None
    }
    pub fn thumbnail(&self, key: Key) -> Option<(Key, &Frame)> {
        for level in [Level::GridFine, Level::Grid, Level::Strip, Level::Fast] {
            let k = key.thumb(level);
            if let Some(f) = self.get(k) {
                return Some((k, f));
            }
        }
        None
    }
    pub fn memory_bytes(&self) -> usize {
        self.cache.used.iter().sum::<usize>()
            + self.screens.values().map(|v| v.size()).sum::<usize>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancelling_and_immediately_returning_to_the_same_sensor_queues_a_retry() {
        let key = Key {
            epoch: 2,
            id: 12,
            jpg: false,
            level: Level::Sensor,
        };
        let shared = Arc::new(Shared::default());
        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut q = shared.queue.lock().unwrap();
            q.sensor = Some((key, cancel.clone()));
            q.active.insert(key);
        }
        let pool = Pool {
            shared: shared.clone(),
            rx: mpsc::channel().1,
        };
        let item = Work {
            key,
            photo: Arc::new(Photo {
                primary: crate::catalog::Asset {
                    path: "camera.ARW".into(),
                    kind: Kind::Arw,
                    len: 200,
                    modified: 0,
                },
                jpeg: None,
            }),
            screen: None,
        };
        pool.schedule(vec![item.clone()], VecDeque::new());
        assert!(!cancel.load(Ordering::Relaxed));
        assert!(shared.queue.lock().unwrap().todo.is_empty());
        pool.schedule(vec![], VecDeque::new());
        assert!(cancel.load(Ordering::Relaxed));
        pool.schedule(vec![item.clone(), item], VecDeque::new());
        let q = shared.queue.lock().unwrap();
        assert_eq!(q.todo.len(), 1);
        assert_eq!(q.todo[0].key, key);
        assert!(cancel.load(Ordering::Relaxed));
    }

    #[test]
    fn grid_speculation_is_separate_replaceable_and_honors_cache_settings() {
        let shared = Arc::new(Shared::default());
        let mut loader = Loader {
            pool: Pool {
                shared: shared.clone(),
                rx: mpsc::channel().1,
            },
            cache: Cache::default(),
            epoch: 0,
            wanted: HashSet::new(),
            screens: HashMap::new(),
        };
        loader.set_view(None, true, None);
        loader.set_thumbnails(crate::thumbnails::Thumbnails::new(Default::default(), true));
        let work = |id| Work {
            key: Key {
                epoch: 0,
                id,
                jpg: false,
                level: Level::Grid,
            },
            photo: Arc::new(Photo {
                primary: crate::catalog::Asset {
                    path: format!("{id}.ARW").into(),
                    kind: Kind::Arw,
                    len: 200,
                    modified: 0,
                },
                jpeg: None,
            }),
            screen: None,
        };
        loader.request_grid(vec![work(1)], vec![work(2)], vec![work(3)]);
        {
            let q = shared.queue.lock().unwrap();
            assert_eq!(q.todo.len(), 1);
            assert_eq!(q.todo[0].key.id, 1);
            assert_eq!(q.nearby[0].key.id, 2);
            assert_eq!(q.idle[0].0.key.id, 3);
            assert!(!loader.wanted.contains(&work(3).key));
        }
        loader.thumbnails().unwrap().enable(false);
        loader.request_grid(vec![work(4)], vec![], vec![work(5)]);
        {
            let q = shared.queue.lock().unwrap();
            assert_eq!(q.todo[0].key.id, 4);
            assert!(q.nearby.is_empty() && q.idle.is_empty());
        }
        loader.thumbnails().unwrap().enable(true);
        loader.request_grid(vec![], vec![work(6)], vec![work(7)]);
        loader.reset();
        let q = shared.queue.lock().unwrap();
        assert!(q.todo.is_empty() && q.nearby.is_empty() && q.idle.is_empty());
    }

    #[test]
    fn screen_bytes_follow_the_window_and_are_shared_only_with_the_same_raw() {
        // No live decoders. Inspect both queues before workers can drain them.
        let shared = Arc::new(Shared::default());
        let mut loader = Loader {
            pool: Pool {
                shared: shared.clone(),
                rx: mpsc::channel().1,
            },
            cache: Cache::default(),
            epoch: 0,
            wanted: HashSet::new(),
            screens: HashMap::new(),
        };
        let photo = Arc::new(Photo {
            primary: crate::catalog::Asset {
                path: "test.ARW".into(),
                kind: Kind::Arw,
                len: 100,
                modified: 0,
            },
            jpeg: None,
        });
        let key = |id| Key {
            epoch: 0,
            id,
            jpg: false,
            level: Level::Fast,
        };
        let work = |k| Work {
            key: k,
            photo: photo.clone(),
            screen: None,
        };
        loader.set_view(Some(key(1)), false, None);
        let jpg = Key {
            jpg: true,
            ..key(1)
        };
        loader.request(
            vec![
                work(key(1)),
                work(key(1).at(Level::Strip)),
                work(jpg),
                work(key(1).at(Level::Fit)),
            ],
            vec![],
            (2..SCREEN_SLOTS + 10)
                .map(|i| (key(i), photo.clone()))
                .collect(),
            true,
        );
        assert_eq!(loader.screens.len(), SCREEN_SLOTS);
        {
            let q = shared.queue.lock().unwrap();
            assert!(Arc::ptr_eq(
                q.todo[0].screen.as_ref().unwrap(),
                q.todo[1].screen.as_ref().unwrap()
            ));
            assert!(q.todo[2].screen.is_none());
            assert!(q.todo[3].screen.is_none());
            assert_eq!(q.ahead.len(), SCREEN_SLOTS - 1);
        }
        let next = loader.screens[&key(2)].clone();
        let previous = loader.screens[&key(1)].clone();
        assert!(!previous.ready());
        loader.request(vec![work(key(2))], vec![key(1), key(999)], vec![], true);
        assert_eq!(loader.screens.len(), 2);
        assert!(Arc::ptr_eq(&previous, &loader.screens[&key(1)]));
        assert!(shared.queue.lock().unwrap().ahead.is_empty());
        loader.request(vec![work(key(2))], vec![], vec![], false);
        assert_eq!(loader.screens.len(), 1);
        assert!(Arc::ptr_eq(&next, &loader.screens[&key(2)]));
        assert!(shared.queue.lock().unwrap().ahead.is_empty());
        loader.reset();
        assert!(loader.screens.is_empty());
        assert!(shared.queue.lock().unwrap().todo.is_empty());
        assert_eq!(loader.epoch(), 1);
    }
    #[test]
    fn large_surfaces_leave_the_cache_when_the_focus_or_decoder_changes() {
        let mut cache = Cache::default();
        let k = Key {
            epoch: 1,
            id: 5,
            jpg: false,
            level: Level::Fast,
        };
        for i in 0..150 {
            cache.put(
                Key {
                    id: i,
                    ..k.at(Level::Strip)
                },
                Err("missing".into()),
            );
        }
        cache.put(k, Err("missing".into()));
        cache.put(k.at(Level::Full), Err("missing".into()));
        cache.set_view(Some(k), false, Some(Level::Sensor));
        assert!(cache.used[0] <= 12 * MB);
        assert_eq!(cache.used[3], 0);
        assert!(cache.get(k).is_some());
        cache.put(k.at(Level::Sensor), Err("missing".into()));
        cache.set_view(Some(k), false, Some(Level::SystemRaw));
        assert_eq!(cache.used[3], 0);
        cache.put(k.at(Level::Fit), Err("missing".into()));
        cache.set_view(Some(Key { id: 7, ..k }), true, None);
        assert_eq!(cache.used[1..], [0, 0, 0]);
    }
    #[test]
    fn pinned_preview_and_full_bitmap_outlive_only_the_comparison() {
        let key = |id| Key {
            epoch: 3,
            id,
            jpg: false,
            level: Level::Fast,
        };
        let mut c = Cache {
            reference: Some(key(1)),
            ..Default::default()
        };
        c.put(key(1), Err("pin".into()));
        c.put(key(1).at(Level::Full), Err("pin".into()));
        c.put(key(2).at(Level::Full), Err("candidate".into()));
        c.set_view(Some(key(3)), false, None);
        assert!(c.get(key(1).at(Level::Full)).is_some());
        assert!(c.get(key(2).at(Level::Full)).is_none());
        for id in 3..800 {
            c.put(key(id), Err("test".into()));
        }
        assert!(c.get(key(1)).is_some());
        c.reference = None;
        c.set_view(Some(key(3)), false, None);
        assert!(c.get(key(1).at(Level::Full)).is_none());
    }

    #[test]
    fn lru_keeps_recent_and_budgets_do_not_compete() {
        let mut cache = Cache::default();
        let key = |id| Key {
            epoch: 1,
            id,
            jpg: false,
            level: Level::Fast,
        };
        cache.put(key(0).at(Level::Strip), Err("missing".into()));
        for i in 0..CAP[1] / (128 * 1024) {
            cache.put(key(i), Err("error".into()));
        }
        assert!(cache.get(key(0)).is_some());
        cache.put(key(2000), Err("error".into()));
        assert!(cache.get(key(0)).is_some());
        assert!(cache.get(key(1)).is_none());
        assert!(cache.get(key(0).at(Level::Strip)).is_some());
        assert_eq!(cache.used[1], CAP[1]);
    }
}
