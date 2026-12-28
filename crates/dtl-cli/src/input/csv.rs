//! Reading CSV. White space around a value is dropped, unless it is quoted.

use dtl::Value;
use std::io::BufRead;
use std::sync::Arc;

pub struct Rows<R> {
    reader: R,
    delimiter: Vec<u8>,
    /// Names for the values of each row, if rows become objects.
    names: Option<Vec<Arc<str>>>,
    wants_names: bool,
    /// How many values every row must have, once that is known.
    width: Option<usize>,
    line: usize,
    finished: bool,
}

const SPACE: [u8; 5] = [b' ', b'\t', b'\n', b'\r', 0x0c];

impl<R: BufRead> Rows<R> {
    pub fn new(reader: R, delimiter: &str, wants_names: bool) -> Self {
        let delimiter = delimiter.as_bytes().to_vec();
        Rows { reader, delimiter, names: None, wants_names, width: None, line: 0, finished: false }
    }

    /// Reads one line, up to and including its ending.
    fn read_line(&mut self, into: &mut Vec<u8>) -> Result<bool, String> {
        let count = self.reader.read_until(b'\n', into).map_err(|error| error.to_string())?;
        if self.line == 0 && into.starts_with(b"\xef\xbb\xbf") {
            into.drain(..3); // A byte order mark, which Excel adds.
        }
        self.line += usize::from(count > 0);
        Ok(count > 0)
    }

    /// Reads the values of one row, which can cover several lines.
    fn row(&mut self) -> Result<Option<Vec<String>>, String> {
        let mut text = Vec::new();
        if !self.read_line(&mut text)? {
            return Ok(None);
        }
        let first_line = self.line;
        let mut values = Vec::new();
        let mut at = 0;
        loop {
            while at < text.len() && SPACE.contains(&text[at]) && !self.delimiter_at(&text, at) {
                at += 1;
            }
            let value = if text.get(at) == Some(&b'"') {
                self.quoted(&mut text, &mut at, first_line)?
            } else {
                self.plain(&text, &mut at)?
            };
            values.push(String::from_utf8_lossy(&value).into_owned());
            if at >= text.len() {
                return Ok(Some(values));
            }
            at += self.delimiter.len();
        }
    }

    fn delimiter_at(&self, text: &[u8], at: usize) -> bool {
        !self.delimiter.is_empty() && text[at..].starts_with(&self.delimiter)
    }

    /// Reads up to the next delimiter or the end of the line.
    fn plain(&self, text: &[u8], at: &mut usize) -> Result<Vec<u8>, String> {
        let start = *at;
        while *at < text.len() && !self.delimiter_at(text, *at) {
            if text[*at] == b'"' {
                return Err(format!(
                    "line {}: a quote is inside a value that is not quoted",
                    self.line
                ));
            }
            *at += 1;
        }
        let value = &text[start..*at];
        let length =
            value.iter().rposition(|byte| !SPACE.contains(byte)).map_or(0, |last| last + 1);
        Ok(value[..length].to_vec())
    }

    /// Reads a quoted value, adding lines to `text` until its closing quote.
    fn quoted(
        &mut self,
        text: &mut Vec<u8>,
        at: &mut usize,
        first_line: usize,
    ) -> Result<Vec<u8>, String> {
        let mut value = Vec::new();
        *at += 1;
        loop {
            match text.get(*at).copied() {
                None if !self.read_line(text)? => {
                    return Err(format!("line {first_line}: a quote is not closed"));
                }
                None => continue,
                Some(b'"') if text.get(*at + 1) == Some(&b'"') => {
                    value.push(b'"');
                    *at += 2;
                }
                Some(b'"') => break,
                Some(byte) => {
                    value.push(byte);
                    *at += 1;
                }
            }
        }
        *at += 1;
        while *at < text.len() && !self.delimiter_at(text, *at) {
            if !SPACE.contains(&text[*at]) {
                return Err(format!("line {}: there is text after a closing quote", self.line));
            }
            *at += 1;
        }
        Ok(value)
    }

    fn record(&mut self) -> Result<Option<Value>, String> {
        loop {
            let Some(values) = self.row()? else { return Ok(None) };
            let width = *self.width.get_or_insert(values.len());
            // A blank line is not a row, unless rows have only one value.
            if width > 1 && values.len() == 1 && values[0].is_empty() {
                continue;
            }
            if values.len() != width {
                let found = values.len();
                return Err(format!("line {}: expected {width} values, found {found}", self.line));
            }
            if self.wants_names && self.names.is_none() {
                self.names = Some(values.into_iter().map(Arc::from).collect());
                continue;
            }
            let values = values.into_iter().map(Value::text);
            return Ok(Some(match &self.names {
                Some(names) => Value::Object(names.iter().cloned().zip(values).collect()),
                None => Value::Array(values.collect()),
            }));
        }
    }
}

impl<R: BufRead> Iterator for Rows<R> {
    type Item = Result<Value, String>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.finished {
            return None;
        }
        let record = self.record().transpose();
        self.finished = !matches!(record, Some(Ok(_)));
        record
    }
}
