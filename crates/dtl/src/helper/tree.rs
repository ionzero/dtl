//! Nested data being built up one path at a time.

use crate::size::Tally;
use crate::transform::MAX_DATA_DEPTH;
use crate::Error;
use dtl_values::Value;
use indexmap::IndexMap;
use std::sync::Arc;

/// Keeps a path such as `a.999999999` from filling memory with empty items.
const MAX_ITEMS: usize = 1_000_000;

pub enum Tree {
    Leaf(Value),
    List(Vec<Tree>),
    Object(IndexMap<Arc<str>, Tree>),
}

impl Tree {
    pub fn object() -> Self {
        Tree::Object(IndexMap::new())
    }

    /// Puts `value` at the end of a path, creating or replacing whatever is
    /// needed on the way. A list is created where the next key is a position.
    ///
    /// With `append`, a key of `+` adds to the end of a list. `tally` counts the
    /// empty items that a position far from the end needs.
    pub fn set(
        &mut self,
        path: &[String],
        value: Value,
        append: bool,
        tally: &mut Tally,
    ) -> Result<(), Error> {
        if path.len() > MAX_DATA_DEPTH {
            return Err(Error::TooDeep { limit: MAX_DATA_DEPTH });
        }
        let Some((key, rest)) = path.split_first() else {
            *self = Tree::Leaf(value);
            return Ok(());
        };
        let adds = append && key == "+";
        self.make_room_for(key, adds);
        match self {
            Tree::List(items) if adds && rest.is_empty() => {
                match value {
                    Value::Array(more) => items.extend(more.iter().map(Tree::Leaf)),
                    single => items.push(Tree::Leaf(single)),
                }
                Ok(())
            }
            Tree::List(items) => {
                let at = if adds { items.len() } else { key.parse().unwrap_or(usize::MAX) };
                if at >= MAX_ITEMS {
                    return Err(Error::RangeTooLong { limit: MAX_ITEMS });
                }
                if at >= items.len() {
                    tally.add_values(at + 1 - items.len())?;
                    items.resize_with(at + 1, || Tree::Leaf(Value::Undefined));
                }
                items[at].set(rest, value, append, tally)
            }
            Tree::Object(fields) => fields
                .entry(key.as_str().into())
                .or_insert(Tree::Leaf(Value::Undefined))
                .set(rest, value, append, tally),
            Tree::Leaf(_) => unreachable!("made into a list or object above"),
        }
    }

    /// Makes this a list or object that can hold `key`.
    fn make_room_for(&mut self, key: &str, adds: bool) {
        let is_position = adds || (!key.is_empty() && key.bytes().all(|b| b.is_ascii_digit()));
        let tree = match std::mem::replace(self, Tree::Leaf(Value::Undefined)) {
            // Open up existing data one level at a time, as paths reach it.
            Tree::Leaf(value) => match Tree::open(value) {
                Tree::Leaf(_) if is_position => Tree::List(Vec::new()),
                Tree::Leaf(_) => Tree::object(),
                opened => opened,
            },
            tree => tree,
        };
        *self = match tree {
            // A list with a named key has to become an object.
            Tree::List(items) if !is_position => {
                let fields = items.into_iter().enumerate();
                Tree::Object(fields.map(|(at, item)| (at.to_string().into(), item)).collect())
            }
            tree => tree,
        };
    }

    fn open(value: Value) -> Tree {
        match value {
            Value::Array(items) => Tree::List(items.iter().map(Tree::Leaf).collect()),
            Value::Object(fields) => {
                Tree::Object(fields.iter().map(|(key, value)| (key, Tree::Leaf(value))).collect())
            }
            leaf => Tree::Leaf(leaf),
        }
    }

    pub fn into_value(self) -> Value {
        match self {
            Tree::Leaf(value) => value,
            Tree::List(items) => Value::Array(items.into_iter().map(Tree::into_value).collect()),
            Tree::Object(fields) => Value::Object(
                fields.into_iter().map(|(key, value)| (key, value.into_value())).collect(),
            ),
        }
    }
}

impl From<Value> for Tree {
    fn from(value: Value) -> Self {
        Tree::Leaf(value)
    }
}
