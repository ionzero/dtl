//! Reading and writing JSON, with numbers kept exact.

use crate::bytes::Encoding;
use crate::{Number, Value};
use serde_json::{Map, Value as Json};

/// A number too large for DTL becomes `undefined`.
pub fn from_json(json: Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Bool(value) => Value::Boolean(value),
        Json::Number(number) => Number::parse(&number.to_string()).into(),
        Json::String(text) => Value::text(text),
        Json::Array(items) => Value::Array(items.into_iter().map(from_json).collect()),
        Json::Object(fields) => Value::Object(
            fields.into_iter().map(|(key, value)| (key.into(), from_json(value))).collect(),
        ),
    }
}

/// JSON has no `undefined`: such fields are left out, and such items become
/// null. Bytes are written as base64, and a regex as it appears in DTL.
/// Gives `None` when the value itself is `undefined`.
pub fn to_json(value: &Value) -> Option<Json> {
    Some(match value {
        Value::Undefined => return None,
        Value::Null => Json::Null,
        Value::Boolean(value) => Json::Bool(*value),
        Value::Number(number) => serde_json::from_str(&number.to_string()).unwrap_or(Json::Null),
        Value::Text(text) => Json::String(text.to_string()),
        Value::Bytes(bytes) => Encoding::Base64.to_text(bytes).map_or(Json::Null, Json::String),
        Value::Regex(regex) => Json::String(format!("/{}/{}", regex.pattern, regex.flags)),
        Value::Array(items) => {
            items.iter().map(|item| to_json(&item).unwrap_or(Json::Null)).collect()
        }
        Value::Object(fields) => Json::Object(
            fields
                .iter()
                .filter_map(|(key, value)| Some((key.to_string(), to_json(&value)?)))
                .collect::<Map<_, _>>(),
        ),
    })
}
