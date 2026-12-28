//! Reading transforms that people write.

use crate::failure::{usage, Failure};
use crate::input;
use dtl::Value;

/// An expression, with or without its `(:` and `:)`, or a transform in JSON.
pub fn from_text(source: &str, strict_json: bool) -> Value {
    let trimmed = source.trim();
    if trimmed.starts_with('{') && trimmed.ends_with('}') {
        // `{ ('a' 1) }` is an expression, and is not JSON.
        if let Ok(transform) = input::json(trimmed, strict_json) {
            return transform;
        }
    }
    if dtl::syntax::extract(trimmed).is_some() {
        return Value::text(trimmed);
    }
    Value::text(format!("(: {source} :)"))
}

pub fn from_file(file: &str, strict_json: bool) -> Result<Value, Failure> {
    let text = std::fs::read_to_string(file).map_err(|error| error.to_string());
    let value = text.and_then(|text| input::json(&text, strict_json));
    value.map_err(|error| usage(format!("cannot load {file}: {error}")))
}
