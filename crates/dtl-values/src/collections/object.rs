use super::field_list::FieldList;
use super::{Inside, REMOTE};
use crate::host::{Remote, Step};
use crate::Value;
use std::sync::Arc;

/// Keys keep the order in which they were added.
#[derive(Debug, Clone, Default)]
pub struct Object {
    fields: Fields,
    inside: Inside,
}

#[derive(Debug, Clone)]
enum Fields {
    Here(Arc<FieldList>),
    WithHost(Remote),
}

impl Default for Fields {
    fn default() -> Self {
        Fields::Here(Arc::default())
    }
}

impl Object {
    pub(crate) fn remote(remote: Remote) -> Self {
        Object { fields: Fields::WithHost(remote), inside: REMOTE }
    }

    pub(crate) fn inside(&self) -> Inside {
        self.inside
    }

    pub fn len(&self) -> usize {
        match &self.fields {
            Fields::Here(fields) => fields.len(),
            Fields::WithHost(remote) => remote.keys().len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn get(&self, key: &str) -> Option<Value> {
        match &self.fields {
            Fields::Here(fields) => fields.get(key).cloned(),
            Fields::WithHost(remote) => remote.get(Step::Key(key.into())),
        }
    }

    /// The field at a position, in the order they were added.
    pub fn entry(&self, index: usize) -> Option<(Arc<str>, Value)> {
        match &self.fields {
            Fields::Here(fields) => fields.at(index).cloned(),
            Fields::WithHost(remote) => match remote.keys().get(index) {
                Some(Value::Text(key)) => {
                    let value = remote.get(Step::Key(key.clone())).unwrap_or_default();
                    Some((key, value))
                }
                _ => None,
            },
        }
    }

    pub fn keys(&self) -> Box<dyn Iterator<Item = Arc<str>> + '_> {
        match &self.fields {
            Fields::Here(fields) => Box::new(fields.iter().map(|(key, _)| key.clone())),
            Fields::WithHost(remote) => {
                let keys = remote.keys();
                let text = |key| if let Value::Text(key) = key { Some(key) } else { None };
                Box::new((0..keys.len()).filter_map(move |at| keys.get(at).and_then(text)))
            }
        }
    }

    pub fn iter(&self) -> Box<dyn Iterator<Item = (Arc<str>, Value)> + '_> {
        match &self.fields {
            Fields::Here(fields) => Box::new(fields.iter().cloned()),
            Fields::WithHost(_) => Box::new(self.keys().map(|key| {
                let value = self.get(&key).unwrap_or_default();
                (key, value)
            })),
        }
    }

    /// Adds fields. A key that is already present keeps its place and takes the
    /// new value.
    pub fn extend(&mut self, fields: impl IntoIterator<Item = (Arc<str>, Value)>) {
        if let Fields::WithHost(_) = self.fields {
            *self = self.iter().collect();
        }
        let Fields::Here(known) = &mut self.fields else { return };
        let known = Arc::make_mut(known);
        let fields = fields.into_iter();
        known.reserve(fields.size_hint().0);
        for (key, value) in fields {
            self.inside.add(key.len(), &value);
            let length = key.len();
            if let Some(old) = known.insert(key, value) {
                self.inside.size = self.inside.size.saturating_sub(old.size() + length);
            }
        }
    }
}

impl FromIterator<(Arc<str>, Value)> for Object {
    fn from_iter<T: IntoIterator<Item = (Arc<str>, Value)>>(fields: T) -> Self {
        let mut object = Object::default();
        object.extend(fields);
        object
    }
}
