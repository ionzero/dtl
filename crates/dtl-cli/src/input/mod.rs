//! Reading each kind of input as a series of records.

mod csv;
mod json5;
mod yaml;

use crate::plan::{Format, Plan};
use dtl::values::from_json;
use dtl::Value;
use std::io::{BufRead, Read};

pub use yaml::is_word as is_yaml_word;

pub type Records = Box<dyn Iterator<Item = Result<Value, String>>>;

/// The records in some input. Lines and CSV rows are read as they are needed, so
/// the input can be larger than memory, or never end.
pub fn records(reader: impl BufRead + 'static, plan: &Plan, strict_json: bool) -> Records {
    let delimiter = plan.input_delimiter.clone();
    let records: Records = match plan.input {
        Format::Unix => Box::new(
            Lines { reader }
                .map(move |line| line.map(|line| Value::from(words(&line, delimiter.as_deref())))),
        ),
        Format::JsonLines => {
            Box::new(Lines { reader }.enumerate().filter_map(|(at, line)| match line {
                Ok(line) if line.trim().is_empty() => None,
                Ok(line) => Some(strict(&line).map_err(|e| format!("line {}: {e}", at + 1))),
                Err(error) => Some(Err(error)),
            }))
        }
        Format::Csv | Format::CsvObjects => {
            let delimiter = delimiter.unwrap_or_default();
            Box::new(csv::Rows::new(reader, &delimiter, plan.input == Format::CsvObjects))
        }
        // A list in JSON can be read as one record for each item.
        Format::Json => {
            match (whole(reader).and_then(|text| json(&text, strict_json)), plan.read_all) {
                (Ok(Value::Array(items)), false) => {
                    Box::new(items.iter().map(Ok).collect::<Vec<_>>().into_iter())
                }
                (document, _) => Box::new(std::iter::once(document)),
            }
        }
        Format::Yaml => {
            Box::new(std::iter::once(whole(reader).and_then(|text| yaml::parse(&text))))
        }
    };
    match plan.input {
        Format::Csv | Format::CsvObjects if plan.read_all => {
            Box::new(std::iter::once_with(move || {
                Ok(Value::Array(records.collect::<Result<_, _>>()?))
            }))
        }
        _ => records,
    }
}

/// Reads JSON, or JSON5 unless `strict_json`.
pub fn json(text: &str, strict_json: bool) -> Result<Value, String> {
    match strict(text) {
        // JSON5 is slower to read, and most files are plain JSON.
        Err(_) if !strict_json => json5::parse(text),
        result => result,
    }
}

fn strict(text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map(from_json).map_err(|error| error.to_string())
}

fn whole(mut reader: impl Read) -> Result<String, String> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes).map_err(|error| error.to_string())?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Lines without their endings, which can be `\n` or `\r\n`.
struct Lines<R> {
    reader: R,
}

impl<R: BufRead> Iterator for Lines<R> {
    type Item = Result<String, String>;

    fn next(&mut self) -> Option<Self::Item> {
        let mut line = Vec::new();
        match self.reader.read_until(b'\n', &mut line) {
            Err(error) => return Some(Err(error.to_string())),
            Ok(0) => return None,
            Ok(_) => {}
        }
        let line = line.strip_suffix(b"\n").unwrap_or(&line);
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        Some(Ok(String::from_utf8_lossy(line).into_owned()))
    }
}

/// The line itself, so that `$0` is all of it and `$1` is the first word. White
/// space at the start makes the first word empty.
fn words(line: &str, delimiter: Option<&str>) -> Vec<Value> {
    let mut found = vec![Value::text(line)];
    match delimiter {
        Some("") => found.extend(line.chars().map(|c| Value::text(c.to_string()))),
        Some(delimiter) => found.extend(line.split(delimiter).map(Value::text)),
        None => {
            let mut rest = line;
            while let Some(at) = rest.find(char::is_whitespace) {
                found.push(Value::text(&rest[..at]));
                rest = rest[at..].trim_start();
            }
            found.push(Value::text(rest));
        }
    }
    found
}
