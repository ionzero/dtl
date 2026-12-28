use crate::Value;
use std::collections::HashMap;
use std::sync::Arc;

/// Up to this many fields, comparing the keys one by one is faster than a hash table,
/// and there is no table to build. Most objects in real data are this small.
const FEW: usize = 12;

/// Keys and their values, in the order in which the keys were added.
#[derive(Debug, Clone, Default)]
pub(super) struct FieldList {
    fields: Vec<(Arc<str>, Value)>,
    /// Where each key is in `fields`. It stays empty while there are only a few.
    positions: HashMap<Arc<str>, usize>,
}

impl FieldList {
    pub fn len(&self) -> usize {
        self.fields.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = &(Arc<str>, Value)> {
        self.fields.iter()
    }

    pub fn at(&self, position: usize) -> Option<&(Arc<str>, Value)> {
        self.fields.get(position)
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        let position = self.position(key)?;
        Some(&self.fields[position].1)
    }

    pub fn reserve(&mut self, count: usize) {
        self.fields.reserve(count);
    }

    /// Adds a field. If the key is already there, it keeps its place, and this gives the
    /// value that it had.
    pub fn insert(&mut self, key: Arc<str>, value: Value) -> Option<Value> {
        if let Some(position) = self.position(&key) {
            return Some(std::mem::replace(&mut self.fields[position].1, value));
        }
        self.fields.push((key, value));
        self.update_positions();
        None
    }

    fn position(&self, key: &str) -> Option<usize> {
        if self.fields.len() <= FEW {
            return self.fields.iter().position(|(known, _)| **known == *key);
        }
        self.positions.get(key).copied()
    }

    /// Adds the last field to `positions`, or all of them when there are no longer few.
    fn update_positions(&mut self) {
        let count = self.fields.len();
        if count <= FEW {
            return;
        }
        let first_new = if count == FEW + 1 { 0 } else { count - 1 };
        for position in first_new..count {
            let key = self.fields[position].0.clone();
            self.positions.insert(key, position);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything has to work the same on both sides of the limit.
    #[test]
    fn small_and_large_lists_act_the_same() {
        let mut list = FieldList::default();
        for count in 1..=3 * FEW as i64 {
            let name = format!("key{count}");
            assert!(list.get(&name).is_none());
            assert!(list.insert(name.as_str().into(), count.into()).is_none());
            assert_eq!(list.len(), count as usize);

            // The first field keeps its place when it gets another value.
            let old = list.insert("key1".into(), (-count).into());
            assert!(matches!(old, Some(Value::Number(_))));
            assert_eq!(list.len(), count as usize);

            for (position, (key, _)) in list.iter().enumerate() {
                assert_eq!(**key, format!("key{}", position + 1));
                assert!(list.get(key).is_some());
            }
        }
        assert!(list.get("key").is_none());
        assert!(list.at(3 * FEW).is_none());
    }
}
