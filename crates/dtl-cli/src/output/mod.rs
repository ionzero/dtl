//! Writing results in each format.

mod csv;
pub mod json;
mod sqlite;
mod unix;
mod yaml;

use crate::args::Args;
use crate::plan::{Format, Plan};
use dtl::Value;
use std::io::{self, Write};

/// Where results go, one after the other.
pub trait Results {
    fn write(&mut self, value: Value) -> io::Result<()>;

    /// Writes what is not there yet. Without this, the output is not complete.
    fn finish(&mut self) -> io::Result<()>;
}

/// The place that the command line asks for.
pub fn results(
    out: impl Write + 'static,
    plan: &Plan,
    args: &Args,
) -> io::Result<Box<dyn Results>> {
    match (plan.output, &args.output_file, &args.output_table) {
        (Format::Sqlite, Some(file), Some(table)) => {
            Ok(Box::new(sqlite::Table::open(file, table, args.columns.clone())?))
        }
        _ => Ok(Box::new(Output::new(out, plan, args))),
    }
}

/// Something that writes one result, or all of them as one.
pub trait Style {
    fn write(&mut self, value: &Value, out: &mut dyn Write) -> io::Result<()>;
}

pub struct Output<W> {
    style: Box<dyn Style>,
    /// Results that are waiting to be written together.
    waiting: Option<Vec<Value>>,
    out: W,
}

impl<W: Write> Output<W> {
    pub fn new(out: W, plan: &Plan, args: &Args) -> Self {
        Output::part(out, plan, args, true)
    }

    /// Makes a part of the output. Only the first can have a header.
    pub fn part(out: W, plan: &Plan, args: &Args, is_first: bool) -> Self {
        let json = json::Json {
            indent: plan.indent,
            color: plan.color && args.output_file.is_none(),
            keep_undefined: args.preserve_undefined,
        };
        let style: Box<dyn Style> = match plan.output {
            Format::Json | Format::JsonLines => Box::new(json),
            Format::Yaml => Box::new(yaml::Yaml),
            Format::Sqlite => unreachable!("SQLite is not text: see results()"),
            Format::Unix => Box::new(unix::Unix {
                delimiter: plan.delimiter.clone(),
                item_for_each_line: plan.read_all,
            }),
            Format::Csv | Format::CsvObjects => Box::new(csv::Csv {
                delimiter: plan.delimiter.clone(),
                columns: args.columns.clone(),
                header_is_due: is_first && !args.skip_header,
            }),
        };
        Output { style, waiting: (!plan.write_each).then(Vec::new), out }
    }

    /// What was written, for results that do not wait.
    pub fn into_text(self) -> W {
        self.out
    }
}

impl<W: Write> Results for Output<W> {
    fn write(&mut self, value: Value) -> io::Result<()> {
        match &mut self.waiting {
            Some(waiting) => {
                waiting.push(value);
                Ok(())
            }
            None => self.style.write(&value, &mut self.out),
        }
    }

    /// Writes what is waiting. One result is written as it is, and several, or
    /// none, as a list.
    fn finish(&mut self) -> io::Result<()> {
        if let Some(mut waiting) = self.waiting.take() {
            let all = if waiting.len() == 1 { waiting.remove(0) } else { waiting.into() };
            self.style.write(&all, &mut self.out)?;
        }
        // Creates the output file, even if there was nothing to write.
        let _ = self.out.write(b"")?;
        self.out.flush()
    }
}

/// A value inside a line of text. Lists and objects are written as JSON.
fn cell(value: &Value) -> String {
    match value {
        Value::Undefined | Value::Null => String::new(),
        Value::Text(text) => text.to_string(),
        Value::Number(number) => number.to_string(),
        other => match dtl::values::to_json(other) {
            Some(serde_json::Value::String(text)) => text,
            json => json.unwrap_or_default().to_string(),
        },
    }
}

/// Every value inside `value`, each with the path that leads to it.
fn flatten(value: &Value, path: &str, flat: &mut Vec<(String, Value)>) {
    let inside = |key: &str| match path {
        "" => key.to_string(),
        path => format!("{path}.{key}"),
    };
    match value {
        Value::Object(fields) => {
            fields.iter().for_each(|(key, value)| flatten(&value, &inside(&key), flat));
        }
        Value::Array(items) => {
            let items = items.iter().enumerate();
            items.for_each(|(at, item)| flatten(&item, &inside(&at.to_string()), flat));
        }
        leaf => flat.push((path.to_string(), leaf.clone())),
    }
}
