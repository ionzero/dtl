//! Reading the arguments given to a helper.

use crate::run::Context;
use crate::Error;
use dtl_values::{Number, Value};
use std::sync::Arc;

/// The argument at `index`, or `undefined` if there are not that many.
pub fn arg(args: &[Value], index: usize) -> Value {
    args.get(index).cloned().unwrap_or_default()
}

/// The argument at `index`, unless it is missing.
pub fn optional(args: &[Value], index: usize) -> Option<&Value> {
    args.get(index).filter(|value| !value.is_missing())
}

impl Context<'_> {
    pub fn text(&self, value: &Value) -> Result<Option<Arc<str>>, Error> {
        Ok(self.coercer().text(value)?.usable())
    }

    pub fn number(&self, value: &Value) -> Result<Option<Number>, Error> {
        Ok(self.coercer().number(value)?.usable())
    }

    /// A number with any fraction dropped, if it is not too large.
    pub fn whole(&self, value: &Value) -> Result<Option<i64>, Error> {
        Ok(self.number(value)?.and_then(|number| number.truncate().to_i64()))
    }

    /// Joins values into one text, as `&` does: missing values are skipped, and
    /// one that cannot be text makes the result `None`.
    pub fn join(&self, values: &[Value], separator: &str) -> Result<Option<String>, Error> {
        let mut parts: Vec<Arc<str>> = Vec::with_capacity(values.len());
        let mut tally = self.run.tally_text();
        tally.add(separator.len().saturating_mul(values.len().saturating_sub(1)))?;
        for value in values {
            match self.text(value)? {
                Some(text) => {
                    tally.add(text.len())?;
                    parts.push(text);
                }
                None if value.is_missing() => parts.push("".into()),
                None => return Ok(None),
            }
        }
        Ok(Some(parts.join(separator)))
    }
}

/// Text, or `undefined` if there is none.
pub fn text_or_undefined(text: Option<impl Into<Arc<str>>>) -> Value {
    text.map_or(Value::Undefined, Value::text)
}

/// Turns a start and end like those of `slice()` into a range that fits.
/// Negative positions count from the end, and a missing end is the end.
pub fn bounds(start: Option<i64>, end: Option<i64>, length: usize) -> std::ops::Range<usize> {
    let length = length as i64;
    let place = |at: i64| (if at < 0 { at + length } else { at }).clamp(0, length) as usize;
    let (start, end) = (place(start.unwrap_or(0)), place(end.unwrap_or(length)));
    start..end.max(start)
}
