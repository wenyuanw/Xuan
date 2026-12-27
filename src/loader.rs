//! A replaceable queue, not a FIFO backlog: fast scrubbing abandons obsolete
//! work. COM decoders never enter the window thread or its message pump.
use crate::{
    catalog::Photo,
    decode::{Decoder, Frame, Level},
};
use std::{
    cell::Cell,
    collections::{HashMap, HashSet, VecDeque},
    sync::{
        Arc, Condvar, Mutex,
        mpsc::{self, Receiver},
    },
    thread,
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
}

pub type Loaded = Result<Frame, String>;

#[derive(Default)]
struct Queue {
    stop: bool,
    todo: VecDeque<Work>,
    active: HashSet<Key>,
}

#[derive(Default)]
struct Shared {
    queue: Mutex<Queue>,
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
                        let work = {
                            let mut q = shared.queue.lock().unwrap();
                            loop {
                                if q.stop {
                                    return;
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
                                    break work;
                                }
                                q = shared.wake.wait(q).unwrap();
                            }
                        };
                        let key = work.key;
                        let result = match &mut decoder {
                            Ok(d) => d.decode(&work.photo, key.jpg, key.level),
                            Err(e) => Err(e.clone()),
                        };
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

    fn schedule(&self, work: Vec<Work>) {
        let mut q = self.shared.queue.lock().unwrap();
        q.todo.clear();
        let mut seen = HashSet::with_capacity(work.len());
        for w in work {
            if !q.active.contains(&w.key) && seen.insert(w.key) {
                q.todo.push_back(w);
            }
        }
        let have_work = !q.todo.is_empty();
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
            if !q.todo.is_empty() {
                self.shared.wake.notify_all();
            }
        }
        ready
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        self.shared.queue.lock().unwrap().stop = true;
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
}

const MB: usize = 1024 * 1024;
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
            let keep = match key.level {
                Level::Full => same && !grid && sensor.is_none(),
                Level::Sensor | Level::SystemRaw => same && !grid && sensor == Some(key.level),
                Level::Fit => !grid && same,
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
        let limit = if class == 0 && self.single {
            12 * MB
        } else {
            CAP[class]
        };
        while self.used[class] + bytes > limit {
            let cold = self
                .items
                .iter()
                .filter(|(k, _)| bucket(k.level) == class)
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
}

impl Loader {
    pub fn new(wakeup: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            pool: Pool::start(wakeup),
            cache: Cache::default(),
            epoch: 0,
            wanted: HashSet::new(),
        }
    }
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
    pub fn reset(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.pool.schedule(Vec::new());
        self.wanted.clear();
        self.cache = Cache::default();
    }
    pub fn set_view(&mut self, current: Option<Key>, grid: bool, sensor: Option<Level>) {
        self.cache.set_view(current, grid, sensor);
    }
    pub fn request(&mut self, mut plan: Vec<Work>) {
        self.wanted.clear();
        plan.retain(|w| self.wanted.insert(w.key) && self.cache.get(w.key).is_none());
        self.pool.schedule(plan);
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
        self.cache.used.iter().sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
