//! Limits on the size of values. They stop growth that would run away, and are
//! not an exact limit on memory.

use crate::run::{Context, Run};
use crate::transform::MAX_DATA_DEPTH;
use crate::Error;
use dtl_values::{Value, VALUE_SIZE};
use std::sync::Arc;

/// Adds up the size of something being built, and stops it when it is too large.
pub(crate) struct Tally<'r> {
    size: usize,
    limit: Option<usize>,
    /// The run whose input there must be room for. How much that is can grow,
    /// while input that stays with the host is read.
    room_for: Option<&'r Run<'r>>,
    setting: &'static str,
}

impl Tally<'_> {
    pub fn add(&mut self, size: usize) -> Result<(), Error> {
        self.size = self.size.saturating_add(size);
        let Some(limit) = self.limit.filter(|limit| self.size > *limit) else { return Ok(()) };
        let limit = limit.max(self.room_for.map_or(0, |run| run.input_size()));
        if self.size > limit {
            return Err(Error::TooLarge { limit, setting: self.setting });
        }
        Ok(())
    }

    /// Makes room for this many small values.
    pub fn add_values(&mut self, count: usize) -> Result<(), Error> {
        self.add(count.saturating_mul(VALUE_SIZE))
    }
}

impl Run<'_> {
    /// For one text or bytes value.
    pub fn tally_text(&self) -> Tally<'_> {
        let limit = self.settings.max_value_size;
        Tally { size: 0, limit, room_for: Some(self), setting: "max_value_size" }
    }

    /// For a list or object.
    pub fn tally_items(&self) -> Tally<'_> {
        let limit = self.settings.max_total_size;
        Tally { size: 0, limit, room_for: Some(self), setting: "max_total_size" }
    }

    /// Checks a value that an expression has made.
    pub fn check_size(&self, value: Value) -> Result<Value, Error> {
        match &value {
            Value::Text(text) => self.tally_text().add(text.len())?,
            Value::Bytes(bytes) => self.tally_text().add(bytes.len())?,
            Value::Array(_) | Value::Object(_) => self.tally_items().add(value.size())?,
            _ => {}
        }
        Ok(value)
    }

    /// Makes the result a complete copy, and checks its size. Unlike data being
    /// worked on, it gets no extra room for the input.
    pub fn finish(&self, value: &Value) -> Result<Value, Error> {
        let limit = self.settings.max_total_size;
        let mut tally = Tally { size: 0, limit, room_for: None, setting: "max_total_size" };
        self.complete(value, 0, &mut tally)
    }

    /// Reads everything in `value` that is still with the host.
    fn complete(&self, value: &Value, depth: usize, tally: &mut Tally) -> Result<Value, Error> {
        self.check_running()?;
        if depth + value.depth() > MAX_DATA_DEPTH {
            return Err(Error::TooDeep { limit: MAX_DATA_DEPTH });
        }
        if value.is_complete() {
            tally.add(value.size())?;
            return Ok(value.clone());
        }
        tally.add_values(1)?;
        Ok(match value {
            Value::Array(items) => {
                let items = items.iter().map(|item| self.complete(&item, depth + 1, tally));
                Value::Array(items.collect::<Result<_, _>>()?)
            }
            Value::Object(fields) => {
                let mut field = |(key, value): (Arc<str>, Value)| {
                    tally.add(key.len())?;
                    let value = self.complete(&value, depth + 1, tally)?;
                    Ok((key, value))
                };
                Value::Object(fields.iter().map(&mut field).collect::<Result<_, Error>>()?)
            }
            other => other.clone(),
        })
    }
}

impl Context<'_> {
    /// Collects the items of a list, stopping as soon as it is too large.
    pub(crate) fn collect(
        &self,
        items: impl Iterator<Item = Result<Value, Error>>,
    ) -> Result<Vec<Value>, Error> {
        let mut tally = self.run.tally_items();
        let checked = |item: Result<Value, Error>| {
            self.run.check_running()?;
            let item = item?;
            tally.add(item.size())?;
            Ok(item)
        };
        items.map(checked).collect()
    }
}
