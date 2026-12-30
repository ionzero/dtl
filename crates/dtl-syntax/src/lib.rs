//! Turns DTL expression text into a syntax tree, and checks stored transforms.
//!
//! This crate knows how DTL is written, not what it means. It never evaluates
//! anything, so editors and storage steps can use it without the rest of DTL.

pub mod ast;
mod builtins;
mod error;
mod grammar;
mod uses;
mod validate;

pub use ast::Expr;
pub use builtins::is_builtin;
pub use error::ParseError;
pub use uses::{Uses, ITEM_HELPERS};
pub use validate::{validate, Checks, Problem, Report};

use grammar::dtl;
use grammar::Nesting;

/// How deeply brackets, `!` and similar constructs may nest. The parser is
/// recursive, so this keeps hostile input from exhausting the stack.
pub const MAX_NESTING: usize = 100;

/// Parses one expression, without its `(:` and `:)` markers.
pub fn parse(source: &str) -> Result<Expr, ParseError> {
    let nesting = Nesting::new(MAX_NESTING);
    dtl::expression(source, &nesting).map_err(|error| {
        if nesting.exceeded() {
            ParseError::too_deep(source, error.location.offset)
        } else {
            ParseError::unexpected(source, &error)
        }
    })
}

/// Returns the expression inside `(: ... :)`, or `None` for ordinary text.
pub fn extract(text: &str) -> Option<&str> {
    text.strip_prefix("(:")?.strip_suffix(":)")
}
