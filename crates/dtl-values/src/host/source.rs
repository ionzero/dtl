use super::cache::{Cache, Slot};
use super::{Host, Reply, Step};
use crate::{Array, Object, Value};
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

/// Paths longer than this are refused. The host's data could contain itself.
const MAX_PATH: usize = 500;

/// Why no more data will be read.
#[derive(Debug, Clone, PartialEq)]
pub enum Stop {
    Failed(String),
    TooDeep {
        limit: usize,
    },
    OutOfTime,
    /// The run is over, and the host's data may be gone.
    Finished,
}

/// The host's data during one run.
///
/// Reading cannot fail for the code that reads: after a failure everything is
/// undefined. Whoever runs the transform checks `stopped()`, so that a failure
/// is never taken for missing data.
pub struct Source {
    host: Mutex<Option<Arc<dyn Host>>>,
    cache: Mutex<Cache>,
    stop: Mutex<Option<Stop>>,
    is_stopped: AtomicBool,
    bytes_read: AtomicUsize,
    next_id: AtomicU64,
    deadline: Option<Instant>,
}

/// A list or object that is still with the host.
#[derive(Clone)]
pub struct Remote {
    source: Arc<Source>,
    place: Arc<Place>,
}

/// Where something is, as a chain back to the top.
struct Place {
    id: u64,
    parent: Option<(Arc<Place>, Step)>,
    depth: usize,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Source {
    pub fn new(host: Arc<dyn Host>, cache_size: usize, deadline: Option<Instant>) -> Arc<Self> {
        Arc::new(Source {
            host: Mutex::new(Some(host)),
            cache: Mutex::new(Cache::new(cache_size)),
            stop: Mutex::new(None),
            is_stopped: AtomicBool::new(false),
            bytes_read: AtomicUsize::new(0),
            next_id: AtomicU64::new(0),
            deadline,
        })
    }

    /// The input itself.
    pub fn root(self: &Arc<Self>) -> Value {
        self.read(None).unwrap_or_default()
    }

    pub fn stopped(&self) -> Option<Stop> {
        if self.is_stopped.load(Relaxed) {
            lock(&self.stop).clone()
        } else {
            None
        }
    }

    /// Lets go of the host. Gives the reason if something had stopped it before.
    pub fn close(&self) -> Option<Stop> {
        let before = self.stopped();
        self.stop(Stop::Finished);
        lock(&self.host).take();
        lock(&self.cache).clear();
        before
    }

    /// Roughly how much data the host has given.
    pub fn bytes_read(&self) -> usize {
        self.bytes_read.load(Relaxed)
    }

    /// Only the first reason counts.
    fn stop(&self, stop: Stop) {
        lock(&self.stop).get_or_insert(stop);
        self.is_stopped.store(true, Relaxed);
    }

    /// Asks the host something, unless it is too late to.
    fn ask<T>(&self, question: impl FnOnce(&dyn Host) -> Result<T, String>) -> Option<T> {
        if self.is_stopped.load(Relaxed) {
            return None;
        }
        if self.deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            self.stop(Stop::OutOfTime);
            return None;
        }
        // Nothing is locked while the host works.
        let host = lock(&self.host).clone()?;
        question(&*host).map_err(|message| self.stop(Stop::Failed(message))).ok()
    }

    fn read(self: &Arc<Self>, parent: Option<(Arc<Place>, Step)>) -> Option<Value> {
        let depth = parent.as_ref().map_or(0, |(place, _)| place.depth + 1);
        if depth > MAX_PATH {
            self.stop(Stop::TooDeep { limit: MAX_PATH });
            return None;
        }
        let place = Place { id: self.next_id.fetch_add(1, Relaxed), parent, depth };
        let reply = self.ask(|host| host.read(&place.path()))?;
        let remote = || Remote { source: self.clone(), place: Arc::new(place) };
        let value = match reply {
            Reply::Array { length } => Value::Array(Array::remote(remote(), length)),
            Reply::Object => Value::Object(Object::remote(remote())),
            Reply::Value(value) => value,
        };
        self.bytes_read.fetch_add(value.size(), Relaxed);
        Some(value)
    }
}

impl Place {
    fn path(&self) -> Vec<Step> {
        let mut path = Vec::with_capacity(self.depth);
        let mut place = self;
        while let Some((parent, step)) = &place.parent {
            path.push(step.clone());
            place = parent;
        }
        path.reverse();
        path
    }
}

impl Remote {
    /// The data one step further in.
    pub fn get(&self, step: Step) -> Option<Value> {
        self.remember(Slot::Inside(self.place.id, step.clone()), || {
            self.source.read(Some((self.place.clone(), step)))
        })
        .filter(|value| !matches!(value, Value::Undefined))
    }

    /// The keys of an object, as a list of text.
    pub fn keys(&self) -> Array {
        let keys = self.remember(Slot::Keys(self.place.id), || {
            let keys = self.source.ask(|host| host.keys(&self.place.path()))?;
            let keys = Value::Array(keys.into_iter().map(Value::Text).collect());
            self.source.bytes_read.fetch_add(keys.size(), Relaxed);
            Some(keys)
        });
        if let Some(Value::Array(keys)) = keys {
            keys
        } else {
            Array::default()
        }
    }

    pub fn is_stopped(&self) -> bool {
        self.source.is_stopped.load(Relaxed)
    }

    fn remember(&self, slot: Slot, read: impl FnOnce() -> Option<Value>) -> Option<Value> {
        let known = lock(&self.source.cache).get(&slot);
        known.or_else(|| {
            let value = read()?;
            lock(&self.source.cache).add(slot, value.clone());
            Some(value)
        })
    }
}

impl fmt::Debug for Remote {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "with the host at {:?}", self.place.path())
    }
}
