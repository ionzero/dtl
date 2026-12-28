//! Writing JSON, in color if it is for a person.

use super::Style;
use dtl::values::to_json;
use dtl::Value;
use std::io::{self, Write};

pub struct Json {
    /// Spaces for each level. 0 puts everything on one line.
    pub indent: usize,
    pub color: bool,
    /// Write undefined fields, as null.
    pub keep_undefined: bool,
}

const GRAY: &str = "90";
const KEY: &str = "35";
const TEXT: &str = "33";
const NUMBER: &str = "32";
const BOOLEAN: &str = "36";
const NULL: &str = "37";

impl Style for Json {
    fn write(&mut self, value: &Value, out: &mut dyn Write) -> io::Result<()> {
        match value {
            // Not JSON, but it tells a person what happened.
            Value::Undefined if !self.keep_undefined => out.write_all(b"undefined")?,
            value => self.value(value, 0, out)?,
        }
        out.write_all(b"\n")
    }
}

impl Json {
    fn value(&self, value: &Value, level: usize, out: &mut dyn Write) -> io::Result<()> {
        match value {
            Value::Array(items) => {
                let items = items.iter().map(|item| (None, item));
                self.group(['[', ']'], items, level, out)
            }
            Value::Object(fields) => {
                let kept =
                    |value: &Value| self.keep_undefined || !matches!(value, Value::Undefined);
                let fields = fields.iter().filter(|(_, value)| kept(value));
                let fields = fields.map(|(key, value)| (Some(quote(&key)), value));
                self.group(['{', '}'], fields, level, out)
            }
            Value::Undefined | Value::Null => self.paint(NULL, "null", out),
            Value::Boolean(value) => self.paint(BOOLEAN, &value.to_string(), out),
            Value::Number(number) => self.paint(NUMBER, &number.to_string(), out),
            Value::Text(text) => self.paint(TEXT, &quote(text), out),
            other => self.paint(TEXT, &to_json(other).unwrap_or_default().to_string(), out),
        }
    }

    fn group(
        &self,
        [open, close]: [char; 2],
        entries: impl Iterator<Item = (Option<String>, Value)>,
        level: usize,
        out: &mut dyn Write,
    ) -> io::Result<()> {
        self.paint(GRAY, &open.to_string(), out)?;
        let mut is_empty = true;
        for (key, value) in entries {
            if !is_empty {
                self.paint(GRAY, ",", out)?;
            }
            is_empty = false;
            self.new_line(level + 1, out)?;
            if let Some(key) = key {
                self.paint(KEY, &key, out)?;
                self.paint(GRAY, ":", out)?;
                if self.indent > 0 {
                    out.write_all(b" ")?;
                }
            }
            self.value(&value, level + 1, out)?;
        }
        if !is_empty {
            self.new_line(level, out)?;
        }
        self.paint(GRAY, &close.to_string(), out)
    }

    fn new_line(&self, level: usize, out: &mut dyn Write) -> io::Result<()> {
        if self.indent == 0 {
            return Ok(());
        }
        write!(out, "\n{:1$}", "", self.indent * level)
    }

    fn paint(&self, color: &str, text: &str, out: &mut dyn Write) -> io::Result<()> {
        if self.color {
            write!(out, "\x1b[{color}m{text}\x1b[39m")
        } else {
            out.write_all(text.as_bytes())
        }
    }
}

fn quote(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}
