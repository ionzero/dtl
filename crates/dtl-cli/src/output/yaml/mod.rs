//! Writing YAML, laid out as the `yaml` package for Node.js does, so that files
//! written by the JavaScript tool stay the same.

mod fold;
mod text;

use super::Style;
use dtl::values::to_json;
use dtl::Value;
use std::io::{self, Write};
use text::{scalar, Place};

pub struct Yaml;

const STEP: &str = "  ";

/// The longest key that can be written without `?` before it.
const MAX_KEY: usize = 1024;

impl Style for Yaml {
    fn write(&mut self, value: &Value, out: &mut dyn Write) -> io::Result<()> {
        let text = match value {
            Value::Undefined => "undefined".to_string(),
            value => {
                let place = Place { indent: "", start: None, is_key: false };
                node(value, &place)
            }
        };
        write!(out, "{text}\n\n")
    }
}

/// Writes a value whose first line continues the current one.
fn node(value: &Value, place: &Place) -> String {
    match value {
        Value::Array(items) => {
            let indent = format!("{}{STEP}", place.indent);
            let inside = Place { indent: &indent, start: None, is_key: false };
            let items = items.iter().map(|item| format!("- {}", node(&item, &inside)));
            block(items.collect(), "[]", place.indent)
        }
        Value::Object(fields) => {
            let fields = fields.iter().filter(|(_, value)| !matches!(value, Value::Undefined));
            let fields = fields.map(|(key, value)| field(&key, &value, place.indent));
            block(fields.collect(), "{}", place.indent)
        }
        Value::Undefined | Value::Null => "null".to_string(),
        Value::Boolean(value) => value.to_string(),
        Value::Number(number) => number.to_string(),
        Value::Text(text) => scalar(text, place),
        other => match to_json(other) {
            Some(serde_json::Value::String(text)) => scalar(&text, place),
            _ => "null".to_string(),
        },
    }
}

fn block(entries: Vec<String>, empty: &str, indent: &str) -> String {
    if entries.is_empty() {
        empty.to_string()
    } else {
        entries.join(&format!("\n{indent}"))
    }
}

fn field(key: &str, value: &Value, indent: &str) -> String {
    let inner = format!("{indent}{STEP}");
    let mut key = scalar(key, &Place { indent: &inner, start: None, is_key: true });
    let is_long = key.chars().count() > MAX_KEY;
    key = if is_long { format!("? {key}\n{indent}:") } else { format!("{key}:") };
    let is_group = |value: &Value| match value {
        Value::Array(items) => !items.is_empty(),
        Value::Object(fields) => !fields.is_empty(),
        _ => false,
    };
    let start = (!is_long && !matches!(value, Value::Array(_) | Value::Object(_)))
        .then(|| key.chars().count() + 1);
    let text = node(value, &Place { indent: &inner, start, is_key: false });
    if is_group(value) && !is_long && text != "{}" {
        format!("{key}\n{inner}{text}")
    } else if text.starts_with('\n') {
        format!("{key}{text}")
    } else {
        format!("{key} {text}")
    }
}
