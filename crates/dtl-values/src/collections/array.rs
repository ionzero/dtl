use super::{Inside, REMOTE};
use crate::host::{Remote, Step};
use crate::Value;
use std::sync::Arc;

#[derive(Debug, Clone, Default)]
pub struct Array {
    items: Items,
    inside: Inside,
}

#[derive(Debug, Clone)]
enum Items {
    Here(Arc<Vec<Value>>),
    WithHost { remote: Remote, length: usize },
}

impl Default for Items {
    fn default() -> Self {
        Items::Here(Arc::default())
    }
}

impl Array {
    pub(crate) fn remote(remote: Remote, length: usize) -> Self {
        Array { items: Items::WithHost { remote, length }, inside: REMOTE }
    }

    pub(crate) fn inside(&self) -> Inside {
        self.inside
    }

    pub fn len(&self) -> usize {
        match &self.items {
            Items::Here(items) => items.len(),
            Items::WithHost { length, .. } => *length,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn get(&self, index: usize) -> Option<Value> {
        match &self.items {
            Items::Here(items) => items.get(index).cloned(),
            Items::WithHost { remote, length } if index < *length => {
                Some(remote.get(Step::Index(index)).unwrap_or_default())
            }
            Items::WithHost { .. } => None,
        }
    }

    /// The items in order. If the host fails, this ends early.
    pub fn iter(&self) -> impl Iterator<Item = Value> + '_ {
        let is_stopped = move || match &self.items {
            Items::Here(_) => false,
            Items::WithHost { remote, .. } => remote.is_stopped(),
        };
        (0..self.len()).map_while(move |index| if is_stopped() { None } else { self.get(index) })
    }

    /// Adds items to the end. The contents are copied only if something else
    /// still refers to them, so building a list step by step stays fast.
    pub fn extend(&mut self, items: impl IntoIterator<Item = Value>) {
        if let Items::WithHost { .. } = self.items {
            *self = self.iter().collect();
        }
        let Items::Here(known) = &mut self.items else { return };
        let known = Arc::make_mut(known);
        for item in items {
            self.inside.add(0, &item);
            known.push(item);
        }
    }
}

impl From<Vec<Value>> for Array {
    fn from(items: Vec<Value>) -> Self {
        let mut inside = Inside::default();
        items.iter().for_each(|item| inside.add(0, item));
        Array { items: Items::Here(Arc::new(items)), inside }
    }
}

impl FromIterator<Value> for Array {
    fn from_iter<T: IntoIterator<Item = Value>>(items: T) -> Self {
        items.into_iter().collect::<Vec<_>>().into()
    }
}
