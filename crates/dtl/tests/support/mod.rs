//! Reading recorded DTL 6.0 cases.
// Each test file uses a different part of this module.
#![allow(dead_code)]

use dtl::values::{from_json, to_json, Number, Regex};
use dtl::Value;
use serde_json::{json, Value as Json};
use std::sync::Arc;

/// Reads a value in which `{"$t": ...}` marks what JSON cannot hold.
pub fn decode(json: &Json) -> Value {
    match json {
        Json::Array(items) => items.iter().map(decode).collect::<Vec<_>>().into(),
        Json::Object(fields) => match fields.get("$t").and_then(Json::as_str) {
            Some("undef") => Value::Undefined,
            // Infinity and NaN: not values in DTL.
            Some("num") => Value::Undefined,
            Some("big") => Number::parse(fields["v"].as_str().unwrap()).into(),
            Some("bytes") => {
                let bytes = fields["v"].as_array().unwrap().iter();
                Value::bytes(bytes.map(|b| b.as_u64().unwrap() as u8).collect::<Vec<_>>())
            }
            Some("regex") => Value::Regex(Arc::new(Regex {
                pattern: fields["v"][0].as_str().unwrap().to_string(),
                flags: fields["v"][1].as_str().unwrap().to_string(),
            })),
            Some(other) => panic!("unknown tag {other}"),
            None => {
                Value::Object(fields.iter().map(|(k, v)| (k.as_str().into(), decode(v))).collect())
            }
        },
        plain => from_json(plain.clone()),
    }
}

/// Whether results agree. DTL 6.0 rounded numbers to doubles, so numbers are
/// compared as doubles; and an undefined field is the same as no field.
pub fn agree(ours: &Value, theirs: &Value) -> bool {
    match (ours, theirs) {
        (Value::Number(ours), Value::Number(theirs)) => ours.to_f64() == theirs.to_f64(),
        (Value::Array(ours), Value::Array(theirs)) => {
            ours.len() == theirs.len() && ours.iter().zip(theirs.iter()).all(|(a, b)| agree(&a, &b))
        }
        (Value::Object(ours), Value::Object(theirs)) => {
            let covers = |a: &dtl::values::Object, b: &dtl::values::Object| {
                a.iter().all(|(key, value)| agree(&value, &b.get(&key).unwrap_or_default()))
            };
            covers(ours, theirs) && covers(theirs, ours)
        }
        (Value::Object(_) | Value::Array(_) | Value::Number(_), _) => false,
        _ if ours.is_missing() || theirs.is_missing() => ours.is_missing() && theirs.is_missing(),
        _ => ours.kind() == theirs.kind() && to_json(ours) == to_json(theirs),
    }
}

pub fn show(value: &Value) -> Json {
    to_json(value).unwrap_or(json!("undefined"))
}

pub mod host;
