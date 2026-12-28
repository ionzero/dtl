use super::Step;
use crate::Value;
use std::collections::HashMap;

/// What is remembered about a list or object, which is known by a number.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Slot {
    Inside(u64, Step),
    Keys(u64),
}

/// Remembers what was read lately, up to a size.
///
/// There are two halves. Values go into the new one, and when it is full it
/// becomes the old one, whose values are dropped. A value that is used again
/// moves back to the new half, so the ones in use stay.
#[derive(Default)]
pub struct Cache {
    new: HashMap<Slot, Value>,
    old: HashMap<Slot, Value>,
    size: usize,
    half: usize,
}

/// What an entry costs besides its value.
const ENTRY_SIZE: usize = 64;

impl Cache {
    pub fn new(size: usize) -> Self {
        Cache { half: size / 2, ..Cache::default() }
    }

    pub fn get(&mut self, slot: &Slot) -> Option<Value> {
        if let Some(value) = self.new.get(slot) {
            return Some(value.clone());
        }
        let value = self.old.remove(slot)?;
        self.add(slot.clone(), value.clone());
        Some(value)
    }

    pub fn add(&mut self, slot: Slot, value: Value) {
        let size = value.size().saturating_add(ENTRY_SIZE);
        if size > self.half {
            return; // It would push out everything else.
        }
        if self.size + size > self.half {
            self.old = std::mem::take(&mut self.new);
            self.size = 0;
        }
        self.size += size;
        self.new.insert(slot, value);
    }

    pub fn clear(&mut self) {
        *self = Cache::default();
    }
}
