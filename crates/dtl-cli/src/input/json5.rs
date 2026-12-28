//! Reading JSON5: JSON with comments, unquoted keys, single quotes and trailing
//! commas. Numbers keep every digit.

use dtl::values::{Number, Object};
use dtl::{Value, MAX_DATA_DEPTH};
use std::iter::Peekable;
use std::str::Chars;
use std::sync::Arc;

pub fn parse(text: &str) -> Result<Value, String> {
    let mut parser = Parser::new(text);
    let value = parser.value(0)?;
    parser.skip()?;
    match parser.next() {
        None => Ok(value),
        Some(c) => Err(parser.unexpected(Some(c))),
    }
}

impl Parser<'_> {
    fn value(&mut self, depth: usize) -> Result<Value, String> {
        if depth > MAX_DATA_DEPTH {
            return Err(format!("nested more than {MAX_DATA_DEPTH} levels deep"));
        }
        self.skip()?;
        match self.peek() {
            Some('{') => self.object(depth),
            Some('[') => self.array(depth),
            Some(quote @ ('"' | '\'')) => {
                self.next();
                self.text(quote).map(Value::text)
            }
            Some(c) if c.is_alphanumeric() || "+-.".contains(c) => self.word(),
            _ => {
                let found = self.next();
                Err(self.unexpected(found))
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<Value, String> {
        self.next();
        let mut items = Vec::new();
        loop {
            self.skip()?;
            if self.take(']') {
                return Ok(items.into());
            }
            items.push(self.value(depth + 1)?);
            self.separator(']')?;
        }
    }

    fn object(&mut self, depth: usize) -> Result<Value, String> {
        self.next();
        let mut fields: Vec<(Arc<str>, Value)> = Vec::new();
        loop {
            self.skip()?;
            if self.take('}') {
                return Ok(Value::Object(fields.into_iter().collect::<Object>()));
            }
            let key = self.key()?;
            self.skip()?;
            if !self.take(':') {
                let found = self.next();
                return Err(self.unexpected(found));
            }
            fields.push((key.into(), self.value(depth + 1)?));
            self.separator('}')?;
        }
    }

    /// Takes a comma, or checks that the end comes next.
    fn separator(&mut self, end: char) -> Result<(), String> {
        self.skip()?;
        if self.take(',') || self.peek() == Some(end) {
            return Ok(());
        }
        let found = self.next();
        Err(self.unexpected(found))
    }

    fn key(&mut self) -> Result<String, String> {
        match self.next() {
            Some(quote @ ('"' | '\'')) => self.text(quote),
            Some(c) if c.is_alphabetic() || "_$\\".contains(c) => {
                let mut key = String::new();
                let mut next = c;
                loop {
                    key.push(if next == '\\' { self.escape()?.unwrap_or(next) } else { next });
                    match self.peek() {
                        Some(c) if c.is_alphanumeric() || "_$\\\u{200c}\u{200d}".contains(c) => {
                            next = c;
                            self.next();
                        }
                        _ => return Ok(key),
                    }
                }
            }
            other => Err(self.unexpected(other)),
        }
    }

    fn text(&mut self, quote: char) -> Result<String, String> {
        let mut text = String::new();
        loop {
            match self.next() {
                Some(c) if c == quote => return Ok(text),
                Some('\\') => text.extend(self.escape()?),
                None | Some('\n' | '\r') => {
                    return Err(format!("{} in text", self.unexpected(None)))
                }
                Some(c) => text.push(c),
            }
        }
    }

    /// Reads what follows a backslash. An escaped line ending is nothing.
    fn escape(&mut self) -> Result<Option<char>, String> {
        Ok(Some(match self.next() {
            Some('b') => '\u{8}',
            Some('f') => '\u{c}',
            Some('n') => '\n',
            Some('r') => '\r',
            Some('t') => '\t',
            Some('v') => '\u{b}',
            Some('0') => '\0',
            Some('x') => char::from(self.hex(2)? as u8),
            Some('u') => {
                let mut code = self.hex(4)?;
                // Two halves make one character beyond the first 65,536.
                if (0xd800..0xdc00).contains(&code) && self.take('\\') && self.take('u') {
                    let low = self.hex(4)?;
                    code = 0x10000 + ((code - 0xd800) << 10) + (low.wrapping_sub(0xdc00) & 0x3ff);
                }
                char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER)
            }
            Some('\n' | '\u{2028}' | '\u{2029}') => return Ok(None),
            Some('\r') => {
                self.take('\n');
                return Ok(None);
            }
            Some(c) => c,
            None => return Err(self.unexpected(None)),
        }))
    }

    fn hex(&mut self, count: usize) -> Result<u32, String> {
        let mut code = 0;
        for _ in 0..count {
            let next = self.next();
            let digit = next.and_then(|c| c.to_digit(16)).ok_or_else(|| self.unexpected(next))?;
            code = code << 4 | digit;
        }
        Ok(code)
    }

    /// Reads a number, or a word such as `true`.
    fn word(&mut self) -> Result<Value, String> {
        let mut word = String::new();
        while let Some(c) = self.peek().filter(|c| c.is_alphanumeric() || "+-.".contains(*c)) {
            word.push(c);
            self.next();
        }
        let digits = word.trim_start_matches(['+', '-']);
        Ok(match (word.as_str(), digits) {
            ("true", _) => true.into(),
            ("false", _) => false.into(),
            ("null", _) => Value::Null,
            // Not numbers in DTL.
            (_, "Infinity" | "NaN") => Value::Undefined,
            (_, digits) if word.len() - digits.len() <= 1 && !digits.is_empty() => {
                let sign = if word.starts_with('-') { "-" } else { "" };
                let text = format!("{sign}{}", digits.strip_suffix('.').unwrap_or(digits));
                let number = Number::parse(&text);
                Value::Number(
                    number.ok_or_else(|| format!("unexpected {word} at line {}", self.line))?,
                )
            }
            _ => return Err(format!("unexpected {word} at line {}", self.line)),
        })
    }
}

// ---- Going through the text ----

/// Goes through some text a character at a time, and knows where it is.
struct Parser<'t> {
    chars: Peekable<Chars<'t>>,
    line: usize,
    column: usize,
}

impl<'t> Parser<'t> {
    fn new(text: &'t str) -> Self {
        Parser { chars: text.chars().peekable(), line: 1, column: 0 }
    }

    fn next(&mut self) -> Option<char> {
        let next = self.chars.next();
        match next {
            Some('\n') => (self.line, self.column) = (self.line + 1, 0),
            _ => self.column += 1,
        }
        next
    }

    fn peek(&mut self) -> Option<char> {
        self.chars.peek().copied()
    }

    /// Takes the next character if it is this one.
    fn take(&mut self, wanted: char) -> bool {
        let found = self.peek() == Some(wanted);
        if found {
            self.next();
        }
        found
    }

    /// For a character that has just been read.
    fn unexpected(&self, found: Option<char>) -> String {
        let found = found.map_or("end of file".to_string(), |c| format!("character {c:?}"));
        format!("unexpected {found} at line {}, column {}", self.line, self.column)
    }

    /// Skips white space and comments.
    fn skip(&mut self) -> Result<(), String> {
        loop {
            match self.peek() {
                Some(c) if c.is_whitespace() || c == '\u{feff}' => {
                    self.next();
                }
                Some('/') => {
                    self.next();
                    match self.next() {
                        Some('/') => while self.next().is_some_and(|c| c != '\n') {},
                        Some('*') => loop {
                            match self.next() {
                                Some('*') if self.take('/') => break,
                                Some(_) => {}
                                None => return Err(self.unexpected(None)),
                            }
                        },
                        other => return Err(self.unexpected(other)),
                    }
                }
                _ => return Ok(()),
            }
        }
    }
}
