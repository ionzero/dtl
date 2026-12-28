//! Checks a stored transform without running it.

use crate::ast::Expr;
use crate::{extract, parse, ParseError};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;

/// How many levels of expression text inside expression text to follow.
const MAX_NESTED_TEXT: usize = 50;

#[derive(Debug, Default, Serialize)]
pub struct Report {
    /// Expressions and regexes that are malformed. Any entry makes the transform invalid.
    pub errors: Vec<Problem<ParseError>>,
    /// Things that depend on what the host provides at run time.
    pub warnings: Vec<Problem<String>>,
    /// Every helper the transform calls.
    pub helpers: BTreeSet<String>,
}

impl Report {
    pub fn is_valid(&self) -> bool {
        self.errors.is_empty()
    }
}

#[derive(Debug, Serialize)]
pub struct Problem<T> {
    /// Where the expression is in the transform, such as `$.out.total`.
    pub path: String,
    pub expression: String,
    pub problem: T,
}

/// What this crate cannot know by itself.
pub struct Checks<'a> {
    /// Whether the host provides a helper.
    pub is_known_helper: &'a dyn Fn(&str) -> bool,
    /// What is wrong with a regex, given its pattern and flags.
    pub regex_problem: &'a dyn Fn(&str, &str) -> Option<String>,
}

/// Checks every expression in `transform`, including those inside strings that
/// are passed to helpers.
pub fn validate(transform: &Value, checks: &Checks) -> Report {
    let mut validator = Validator { checks, report: Report::default() };
    validator.value(transform, "$");
    validator.report
}

struct Validator<'a> {
    checks: &'a Checks<'a>,
    report: Report,
}

impl Validator<'_> {
    fn value(&mut self, value: &Value, path: &str) {
        match value {
            Value::String(text) => self.text(text, path, 0),
            Value::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    self.value(item, &format!("{path}[{index}]"));
                }
            }
            Value::Object(fields) => {
                for (name, field) in fields {
                    self.value(field, &format!("{path}.{name}"));
                }
            }
            _ => {}
        }
    }

    fn text(&mut self, text: &str, path: &str, level: usize) {
        let Some(source) = extract(text) else { return };
        if level >= MAX_NESTED_TEXT {
            return self.warn(path, source, "nested too deeply to check".to_string());
        }
        match parse(source) {
            Ok(expr) => self.expression(&expr, source, path, level),
            Err(problem) => self.error(path, source, problem),
        }
    }

    fn expression(&mut self, expr: &Expr, source: &str, path: &str, level: usize) {
        match expr {
            Expr::Text { value } => self.text(value, path, level + 1),
            Expr::Regex { pattern, flags } => {
                if let Some(problem) = (self.checks.regex_problem)(pattern, flags) {
                    let offset = source.find(pattern).unwrap_or(0);
                    let message = format!("invalid regex /{pattern}/: {problem}");
                    self.error(path, source, ParseError::at(source, offset, message));
                }
            }
            Expr::Call { name, .. } => self.helper(name, source, path),
            _ => {}
        }
        expr.for_each_child(&mut |child| self.expression(child, source, path, level));
    }

    /// Warns the first time an unknown helper is seen, not for every call.
    fn helper(&mut self, name: &str, source: &str, path: &str) {
        let is_new = self.report.helpers.insert(name.to_string());
        if is_new && !(self.checks.is_known_helper)(name) {
            self.warn(path, source, format!("unknown helper {name}()"));
        }
    }

    fn error(&mut self, path: &str, source: &str, problem: ParseError) {
        self.report.errors.push(Problem {
            path: path.to_string(),
            expression: source.to_string(),
            problem,
        });
    }

    fn warn(&mut self, path: &str, source: &str, problem: String) {
        self.report.warnings.push(Problem {
            path: path.to_string(),
            expression: source.to_string(),
            problem,
        });
    }
}
