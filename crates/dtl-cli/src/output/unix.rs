//! Writing plain text, one result to a line.

use super::{cell, flatten, Style};
use dtl::Value;
use std::io::{self, Write};

pub struct Unix {
    pub delimiter: String,
    /// Give each item of a list its own line.
    pub item_for_each_line: bool,
}

impl Style for Unix {
    fn write(&mut self, value: &Value, out: &mut dyn Write) -> io::Result<()> {
        match value {
            Value::Array(items) if self.item_for_each_line => {
                items.iter().try_for_each(|item| self.line(&item, out))
            }
            value => self.line(value, out),
        }
    }
}

impl Unix {
    fn line(&self, value: &Value, out: &mut dyn Write) -> io::Result<()> {
        let line = match value {
            Value::Undefined | Value::Null => "undefined".to_string(),
            Value::Array(items) => {
                items.iter().map(|item| cell(&item)).collect::<Vec<_>>().join(&self.delimiter)
            }
            Value::Object(_) => {
                let mut fields = Vec::new();
                flatten(value, "", &mut fields);
                fields.sort_by(|(a, _), (b, _)| a.cmp(b));
                let field = |(key, value): (String, Value)| format!("{key}:{}", cell(&value));
                fields.into_iter().map(field).collect::<Vec<_>>().join(&self.delimiter)
            }
            other => cell(other),
        };
        writeln!(out, "{line}")
    }
}
