//! Byte-accounted UI cache and a single, replaceable decoder lane.
//! Images/Slint handles never cross the worker boundary. One scratch reservation
//! covers decoding; at most one completed RGBA frame waits for the UI.
use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Condvar, Mutex,
    },
    thread::JoinHandle,
};

pub const DESKTOP_BYTES: usize = 32 * 1024 * 1024;
pub const ANDROID_BYTES: usize = 16 * 1024 * 1024;
pub const THUMB_EDGE: u32 = 640;
pub const FRAME_BYTES: usize = THUMB_EDGE as usize * THUMB_EDGE as usize * 4;
pub const QUEUE_LIMIT: usize = 16;
// A secondary metadata guard complements, rather than replaces, the byte budget
// for a long session containing tiny (for example 1x1) images.
const MAX_ENTRIES: usize = 1024;
// Decoder allocation policy is independent of retained thumbnail pixels.
pub const DESKTOP_SCRATCH: u64 = 256 * 1024 * 1024;
pub const ANDROID_SCRATCH: u64 = 96 * 1024 * 1024;

pub struct Cache<T> {
    entries: HashMap<PathBuf, (T, usize, u64)>,
    budget: usize,
    used: usize,
    clock: u64,
}
impl<T: Clone> Cache<T> {
    pub fn new(budget: usize) -> Self {
        Self {
            entries: HashMap::new(),
            budget,
            used: 0,
            clock: 0,
        }
    }
    pub fn bytes(&self) -> usize {
        self.used
    }
    pub fn clear(&mut self) {
        self.entries.clear();
        self.used = 0;
    }
    pub fn get(&mut self, path: &PathBuf) -> Option<T> {
        self.clock += 1;
        let entry = self.entries.get_mut(path)?;
        entry.2 = self.clock;
        Some(entry.0.clone())
    }
    pub fn contains(&self, path: &PathBuf) -> bool {
        self.entries.contains_key(path)
    }
    pub fn insert(&mut self, path: PathBuf, value: T, bytes: usize) -> bool {
        if bytes > self.budget {
            return false;
        }
        if let Some((_, old, _)) = self.entries.remove(&path) {
            self.used -= old;
        }
        while self.used + bytes > self.budget || self.entries.len() >= MAX_ENTRIES {
            let oldest = self
                .entries
                .iter()
                .min_by_key(|(_, (_, _, stamp))| *stamp)
                .map(|(key, _)| key.clone())
                .unwrap();
            self.used -= self.entries.remove(&oldest).unwrap().1;
        }
        self.clock += 1;
        self.used += bytes;
        self.entries.insert(path, (value, bytes, self.clock));
        true
    }
}
#[derive(Debug)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}
impl Frame {
    pub fn valid(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.width <= THUMB_EDGE
            && self.height <= THUMB_EDGE
            && self.bytes.len() == self.width as usize * self.height as usize * 4
    }
}
struct Job {
    path: PathBuf,
    scope: u64,
    cancel: Arc<AtomicBool>,
}
struct Lane {
    queue: VecDeque<Job>,
    active: Option<(PathBuf, u64, Arc<AtomicBool>)>,
    shutdown: bool,
}
pub type ResultFrame = (u64, PathBuf, Result<Frame, String>);
pub type Decode = fn(&std::path::Path, &AtomicBool) -> Result<Frame, String>;
pub struct Scheduler {
    lane: Arc<(Mutex<Lane>, Condvar)>,
    results: mpsc::Receiver<ResultFrame>,
    worker: Option<JoinHandle<()>>,
}
impl Scheduler {
    pub fn new(decode: Decode) -> Self {
        let lane = Arc::new((
            Mutex::new(Lane {
                queue: VecDeque::new(),
                active: None,
                shutdown: false,
            }),
            Condvar::new(),
        ));
        let (sender, results) = mpsc::sync_channel(1);
        let state = lane.clone();
        let worker = std::thread::spawn(move || loop {
            let job = {
                let (lock, wake) = &*state;
                let mut lane = lock.lock().unwrap();
                while lane.queue.is_empty() && !lane.shutdown {
                    lane = wake.wait(lane).unwrap();
                }
                if lane.shutdown {
                    break;
                }
                let job = lane.queue.pop_front().unwrap();
                lane.active = Some((job.path.clone(), job.scope, job.cancel.clone()));
                job
            };
            let result = decode(&job.path, &job.cancel).and_then(|frame| {
                if frame.valid() {
                    Ok(frame)
                } else {
                    Err("Invalid thumbnail dimensions".into())
                }
            });
            // Bounded completion delivery remains cancellable during shutdown.
            let mut event = (job.scope, job.path, result);
            loop {
                if job.cancel.load(Ordering::Acquire) {
                    break;
                }
                match sender.try_send(event) {
                    Ok(()) | Err(mpsc::TrySendError::Disconnected(_)) => break,
                    Err(mpsc::TrySendError::Full(value)) => {
                        event = value;
                        std::thread::sleep(std::time::Duration::from_millis(5));
                    }
                }
            }
            state.0.lock().unwrap().active = None;
        });
        Self {
            lane,
            results,
            worker: Some(worker),
        }
    }
    /// Replace pending work atomically; caller provides visible/draft/prefetch order.
    pub fn replace(&self, scope: u64, paths: &[PathBuf]) {
        let mut lane = self.lane.0.lock().unwrap();
        if let Some((path, old_scope, cancel)) = &lane.active {
            if *old_scope != scope || !paths.contains(path) {
                cancel.store(true, Ordering::Release);
            }
        }
        for job in lane.queue.drain(..) {
            job.cancel.store(true, Ordering::Release);
        }
        let mut seen = std::collections::HashSet::new();
        for path in paths.iter().take(QUEUE_LIMIT) {
            if !seen.insert(path.clone())
                || lane
                    .active
                    .as_ref()
                    .is_some_and(|(p, s, c)| p == path && *s == scope && !c.load(Ordering::Acquire))
            {
                continue;
            }
            lane.queue.push_back(Job {
                path: path.clone(),
                scope,
                cancel: Arc::new(AtomicBool::new(false)),
            });
        }
        self.lane.1.notify_one();
    }
    pub fn results(&self) -> impl Iterator<Item = ResultFrame> + '_ {
        self.results.try_iter()
    }
    pub fn depth(&self) -> (usize, usize) {
        let lane = self.lane.0.lock().unwrap();
        (lane.queue.len(), usize::from(lane.active.is_some()))
    }
}
impl Drop for Scheduler {
    fn drop(&mut self) {
        {
            let mut lane = self.lane.0.lock().unwrap();
            lane.shutdown = true;
            lane.queue.clear();
            if let Some((_, _, cancel)) = &lane.active {
                cancel.store(true, Ordering::Release);
            }
        }
        self.lane.1.notify_one();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
#[cfg(test)]
#[path = "thumbnail_tests.rs"]
mod tests;
