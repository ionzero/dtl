use peg::error::ParseError as PegError;
use peg::str::LineCol;
use serde::Serialize;
use std::fmt;

/// Why an expression could not be parsed, and where.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ParseError {
    pub message: String,
    /// Line and column count characters, starting at 1.
    pub line: usize,
    pub column: usize,
    /// Position in the expression, in bytes.
    pub offset: usize,
}

impl ParseError {
    pub(crate) fn unexpected(source: &str, error: &PegError<LineCol>) -> Self {
        let offset = error.location.offset;
        let found = match source[offset..].chars().next() {
            Some(c) => format!("unexpected {c:?}"),
            None => "unexpected end of expression".to_string(),
        };
        Self::at(source, offset, found)
    }

    pub(crate) fn too_deep(source: &str, offset: usize) -> Self {
        Self::at(source, offset, "expression is nested too deeply".to_string())
    }

    pub(crate) fn at(source: &str, offset: usize, message: String) -> Self {
        let before = &source[..offset];
        let line_start = before.rfind('\n').map_or(0, |i| i + 1);
        ParseError {
            message,
            line: before.matches('\n').count() + 1,
            column: before[line_start..].chars().count() + 1,
            offset,
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at line {}, column {}", self.message, self.line, self.column)
    }
}

impl std::error::Error for ParseError {}
