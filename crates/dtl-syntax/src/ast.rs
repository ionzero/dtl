//! The DTL syntax tree.
//!
//! Parentheses used only for grouping do not appear: the shape of the tree
//! already records them.

use serde::Serialize;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Expr {
    Undefined,
    Boolean {
        value: bool,
    },
    Number {
        value: Number,
    },
    /// Shared with the values that this becomes, as are the names in paths.
    Text {
        value: Arc<str>,
    },
    Regex {
        pattern: String,
        flags: String,
    },

    /// `$a.b`, or `@index` when `internal` is true. `$.` has an empty path.
    Variable {
        internal: bool,
        path: Vec<Key>,
    },
    /// `(...).a.b` or `helper(...).a.b`: a path into the result of another
    /// expression.
    Access {
        target: Box<Expr>,
        path: Vec<Key>,
    },

    /// Operators of equal precedence, read left to right: `a + b - c`.
    ///
    /// Kept flat, not as nested pairs, so that a very long chain cannot make
    /// the tree deep enough to exhaust the stack.
    Chain {
        first: Box<Expr>,
        rest: Vec<Step>,
    },
    /// `a ^ b`, which groups from the right.
    Power {
        base: Box<Expr>,
        exponent: Box<Expr>,
    },
    Not {
        value: Box<Expr>,
    },
    /// `start..end`, or `start..end:step`.
    Range {
        start: Box<Expr>,
        end: Box<Expr>,
        step: Option<Box<Expr>>,
    },

    /// `[a b c]`, or three or more values in parentheses.
    Array {
        items: Vec<Expr>,
    },
    /// `(key value)` or `(key: value)`.
    Pair {
        key: Box<Expr>,
        value: Box<Expr>,
    },
    /// `{...}`. Each entry gives a pair or a list of pairs.
    Object {
        entries: Vec<Expr>,
    },

    /// `name(args)`. `input -> name` is a call to `transform`.
    Call {
        name: String,
        args: Vec<Expr>,
    },
}

/// One operator and its right-hand value in a [`Expr::Chain`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Step {
    pub op: Op,
    pub value: Expr,
}

/// One part of a path.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Key {
    Name(Arc<str>),
    /// `[...]` holding anything other than plain text.
    Computed(Expr),
}

/// A number exactly as written. Turning it into a value is left to the values
/// layer, which has arbitrary precision.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Number {
    pub negative: bool,
    pub radix: u32,
    /// Digits without sign or prefix. Decimals may have a point and exponent.
    pub digits: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Op {
    #[serde(rename = "||")]
    Or,
    #[serde(rename = "&&")]
    And,
    #[serde(rename = "==")]
    Equal,
    #[serde(rename = "!=")]
    NotEqual,
    #[serde(rename = "<")]
    Less,
    #[serde(rename = ">")]
    Greater,
    #[serde(rename = "<=")]
    LessOrEqual,
    #[serde(rename = ">=")]
    GreaterOrEqual,
    #[serde(rename = "<=>")]
    Compare,
    #[serde(rename = "=~")]
    Matches,
    #[serde(rename = "&")]
    Append,
    #[serde(rename = "+")]
    Add,
    #[serde(rename = "-")]
    Subtract,
    #[serde(rename = "*")]
    Multiply,
    #[serde(rename = "/")]
    Divide,
    #[serde(rename = "%")]
    Remainder,
}

impl Expr {
    pub fn text(value: impl Into<Arc<str>>) -> Self {
        Expr::Text { value: value.into() }
    }

    /// Builds a chain, or returns `first` alone when nothing follows it.
    pub(crate) fn chain(first: Expr, rest: Vec<Step>) -> Self {
        if rest.is_empty() {
            return first;
        }
        Expr::Chain { first: Box::new(first), rest }
    }

    /// Calls `visit` on each direct child, including those inside paths.
    pub fn for_each_child<'a>(&'a self, visit: &mut dyn FnMut(&'a Expr)) {
        match self {
            Expr::Undefined
            | Expr::Boolean { .. }
            | Expr::Number { .. }
            | Expr::Text { .. }
            | Expr::Regex { .. } => {}
            Expr::Variable { path, .. } => visit_path(path, visit),
            Expr::Access { target, path } => {
                visit(target);
                visit_path(path, visit);
            }
            Expr::Chain { first, rest } => {
                visit(first);
                rest.iter().for_each(|step| visit(&step.value));
            }
            Expr::Power { base, exponent } => {
                visit(base);
                visit(exponent);
            }
            Expr::Not { value } => visit(value),
            Expr::Range { start, end, step } => {
                visit(start);
                visit(end);
                step.iter().for_each(|step| visit(step));
            }
            Expr::Pair { key, value } => {
                visit(key);
                visit(value);
            }
            Expr::Array { items } => items.iter().for_each(visit),
            Expr::Object { entries } => entries.iter().for_each(visit),
            Expr::Call { args, .. } => args.iter().for_each(visit),
        }
    }
}

fn visit_path<'a>(path: &'a [Key], visit: &mut dyn FnMut(&'a Expr)) {
    for key in path {
        if let Key::Computed(expr) = key {
            visit(expr);
        }
    }
}
