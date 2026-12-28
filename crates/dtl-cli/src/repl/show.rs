//! Printing for people.

use super::Session;
use crate::output::json::Json;
use crate::output::Style;
use dtl::{Error, Value};
use std::io::{self, Write};

/// How many lines of a result to print before stopping.
const MAX_LINES: usize = 100;
/// Text is wrapped at this width.
const WIDTH: usize = 78;

/// Where to print, and how.
#[derive(Clone, Copy)]
pub struct Screen {
    /// Whether a person is looking. If not, nothing is colored or cut short.
    pub is_terminal: bool,
    pub color: bool,
}

#[derive(Clone, Copy)]
pub enum Color {
    Bold,
    Gray,
    Green,
    Cyan,
    Red,
}

impl Screen {
    pub fn paint(&self, color: Color, text: &str) -> String {
        if !self.color {
            return text.to_string();
        }
        let code = match color {
            Color::Bold => "1",
            Color::Gray => "90",
            Color::Green => "32",
            Color::Cyan => "36",
            Color::Red => "31",
        };
        format!("\x1b[{code}m{text}\x1b[0m")
    }

    /// Prints a value as JSON. Stops after a screen or two, unless `all`.
    pub fn value(&self, value: &Value, all: bool) {
        let limit = if all || !self.is_terminal { usize::MAX } else { MAX_LINES };
        let mut out = FirstLines { out: io::stdout().lock(), left: limit };
        let mut json = Json { indent: 4, color: self.color, keep_undefined: false };
        if json.write(value, &mut out).is_err() && out.left == 0 {
            drop(out);
            let note = format!("... only the first {MAX_LINES} lines. Use .view to see it all.");
            println!("{}", self.paint(Color::Gray, &note));
        }
    }

    /// Prints a value on one line, for examples.
    pub fn short(&self, value: &Value) -> String {
        let mut out = Vec::new();
        let _ = Json { indent: 0, color: self.color, keep_undefined: false }.write(value, &mut out);
        String::from_utf8_lossy(&out).trim_end().to_string()
    }

    pub fn error(&self, message: &str) {
        println!("{}", self.paint(Color::Red, message));
    }

    /// Explains what went wrong with an expression, and points at the place.
    pub fn failure(&self, session: &Session, error: &Error) {
        match error {
            Error::Parse { expression, problem } => {
                let line = expression.lines().nth(problem.line - 1).unwrap_or(expression);
                println!("  {line}");
                let pointer = format!("  {:1$}^ {2}", "", problem.column - 1, problem.message);
                self.error(&pointer);
            }
            Error::UnknownHelper(name) => {
                self.error(&error.to_string());
                let similar = super::similar::similar(session, name);
                if !similar.is_empty() {
                    println!("Did you mean {}?", similar.join(", "));
                }
            }
            other => self.error(&other.to_string()),
        }
    }

    /// Prints text broken at spaces, with every line indented.
    pub fn paragraph(&self, text: &str, indent: usize) {
        let mut line = String::new();
        for word in text.split_whitespace() {
            if !line.is_empty() && indent + line.chars().count() + 1 + word.chars().count() > WIDTH
            {
                println!("{:indent$}{line}", "");
                line.clear();
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        println!("{:indent$}{line}", "");
    }
}

/// Passes on a number of lines, and then fails.
struct FirstLines<W> {
    out: W,
    left: usize,
}

impl<W: Write> Write for FirstLines<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.left == 0 {
            return Err(io::Error::other("enough"));
        }
        let mut lines = bytes.iter().enumerate().filter(|(_, byte)| **byte == b'\n');
        let end = lines.nth(self.left - 1).map(|(at, _)| at + 1);
        let part = &bytes[..end.unwrap_or(bytes.len())];
        self.out.write_all(part)?;
        self.left -= part.iter().filter(|byte| **byte == b'\n').count();
        Ok(part.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}
