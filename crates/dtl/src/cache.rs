use std::collections::HashMap;
use std::sync::RwLock;

/// Remembers results by the text they were made from. Safe to share between
/// threads.
pub struct Cache<V> {
    entries: RwLock<HashMap<String, V>>,
}

/// Text built from data could otherwise fill memory. Starting again when full
/// is simple, and cheap because entries are quick to rebuild.
const MAX_ENTRIES: usize = 5_000;

impl<V: Clone> Cache<V> {
    pub fn new() -> Self {
        Cache { entries: RwLock::new(HashMap::new()) }
    }

    /// Returns the stored value for `key`, making it first if needed. Failures
    /// are not stored.
    pub fn get_or_make<E>(&self, key: &str, make: impl FnOnce() -> Result<V, E>) -> Result<V, E> {
        let read = self.entries.read().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(value) = read.get(key) {
            return Ok(value.clone());
        }
        drop(read);
        let value = make()?;
        let mut write = self.entries.write().unwrap_or_else(|poisoned| poisoned.into_inner());
        if write.len() >= MAX_ENTRIES {
            write.clear();
        }
        write.insert(key.to_string(), value.clone());
        Ok(value)
    }
}
