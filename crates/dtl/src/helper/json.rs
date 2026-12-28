//! `to_json()`.

use super::args::{arg, text_or_undefined};
use super::data::numbers_as_text;
use crate::run::Context;
use crate::size::Tally;
use crate::Error;
use dtl_values::{to_json as value_to_json, Object, Value};
use serde::Serialize;
use serde_json::ser::{PrettyFormatter, Serializer};
use std::sync::Arc;

/// The widest indent, as in JavaScript.
const MAX_INDENT: usize = 10;

/// `to_json(value [pretty] [keep_undefined] [numbers_as_text])`. `pretty` is
/// `true`, `'pretty'`, a number of spaces, or the text to indent with.
pub fn to_json(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let mut value = args[0].clone();
    if arg(args, 3).is_true() {
        value = numbers_as_text(&value);
    }
    if arg(args, 2).is_true() {
        value = undefined_as_null(&value);
    }
    let indent = match arg(args, 1) {
        Value::Boolean(true) => " ".repeat(4),
        Value::Text(text) if &*text == "pretty" => " ".repeat(4),
        Value::Text(text) => text.chars().take(MAX_INDENT).collect(),
        Value::Number(size) => {
            let size = context.whole(&Value::Number(size))?.unwrap_or(0);
            " ".repeat(size.clamp(0, MAX_INDENT as i64) as usize)
        }
        _ => String::new(),
    };
    let Some(json) = value_to_json(&value) else { return Ok(Value::Undefined) };
    let mut out = Output { bytes: Vec::new(), tally: context.run.tally_text(), error: None };
    let written = if indent.is_empty() {
        json.serialize(&mut Serializer::new(&mut out))
    } else {
        let format = PrettyFormatter::with_indent(indent.as_bytes());
        json.serialize(&mut Serializer::with_formatter(&mut out, format))
    };
    match out.error {
        Some(error) => Err(error),
        None => {
            Ok(text_or_undefined(written.ok().and_then(|()| String::from_utf8(out.bytes).ok())))
        }
    }
}

/// Collects JSON as it is written, stopping if there is too much of it.
struct Output<'r> {
    bytes: Vec<u8>,
    tally: Tally<'r>,
    error: Option<Error>,
}

impl std::io::Write for Output<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if let Err(error) = self.tally.add(bytes.len()) {
            self.error = Some(error);
            return Err(std::io::Error::other("too large"));
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Makes undefined fields appear in JSON, which has no `undefined`.
fn undefined_as_null(value: &Value) -> Value {
    match value {
        Value::Undefined => Value::Null,
        Value::Object(fields) => {
            let field = |(key, value): (Arc<str>, Value)| (key, undefined_as_null(&value));
            Value::Object(fields.iter().map(field).collect::<Object>())
        }
        Value::Array(items) => {
            Value::Array(items.iter().map(|item| undefined_as_null(&item)).collect())
        }
        other => other.clone(),
    }
}
