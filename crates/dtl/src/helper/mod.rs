//! Helpers: the functions that expressions can call.

mod args;
mod calendar;
mod crypto;
mod data;
mod dates;
mod iterate;
mod json;
mod language;
mod lists;
mod math;
mod objects;
mod pattern;
mod random;
mod registry;
mod sprintf;
mod text;
mod tree;

pub(crate) use registry::Registry;

use crate::run::Context;
use crate::Error;
use dtl_syntax::Expr;
use dtl_values::{Kind, Value};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;

pub(crate) type OnValues = dyn Fn(&Context, &[Value]) -> Result<Value, Error> + Send + Sync;
pub(crate) type OnExpressions = dyn Fn(&Context, &[Expr]) -> Result<Value, Error> + Send + Sync;

/// The text for people about each built-in helper, by its main name.
#[derive(Deserialize)]
struct Documentation {
    syntax: String,
    returns: String,
    description: String,
    #[serde(default)]
    examples: Vec<String>,
}

fn builtin() -> impl Iterator<Item = Helper> {
    let mut documentation: HashMap<String, Documentation> =
        serde_json::from_str(include_str!("docs.json")).expect("docs.json is valid");
    [
        language::helpers(),
        data::helpers(),
        text::helpers(),
        pattern::helpers(),
        lists::helpers(),
        objects::helpers(),
        iterate::helpers(),
        dates::helpers(),
        math::helpers(),
        random::helpers(),
        crypto::helpers(),
    ]
    .into_iter()
    .flatten()
    .map(move |helper| match documentation.remove(&helper.names[0]) {
        Some(text) => Helper {
            examples: text.examples,
            ..helper.documented(&text.syntax, &text.returns, &text.description)
        },
        None => helper,
    })
}

/// A function that expressions can call. Built-in and client helpers are the
/// same kind of thing.
///
/// A helper can have a different function for each type of first argument:
///
/// ```
/// use dtl::{values::Kind, Helper, Value};
///
/// let describe = Helper::new(&["describe"])
///     .on(Kind::Text, |_, _| Ok(Value::text("some text")))
///     .on(Kind::Number, |_, _| Ok(Value::text("a number")))
///     .on_any(|_, _| Ok(Value::text("something else")));
/// ```
#[derive(Clone, Default)]
pub struct Helper {
    /// The main name, then any others.
    pub names: Vec<String>,
    pub syntax: String,
    pub returns: String,
    pub description: String,
    /// Expressions to try, which need no input.
    pub examples: Vec<String>,
    /// In the order they were added, which is also the order in which coercion
    /// tries them.
    by_kind: Vec<(Kind, Arc<OnValues>)>,
    any: Option<Arc<OnValues>>,
    lazy: Option<Arc<OnExpressions>>,
}

impl Helper {
    pub fn new(names: &[&str]) -> Self {
        Helper { names: names.iter().map(|name| name.to_string()).collect(), ..Self::default() }
    }

    /// Runs `body` when the first argument is of this kind.
    pub fn on(
        self,
        kind: Kind,
        body: impl Fn(&Context, &[Value]) -> Result<Value, Error> + Send + Sync + 'static,
    ) -> Self {
        self.on_each(&[kind], body)
    }

    /// Runs `body` when the first argument is of any of these kinds.
    pub fn on_each(
        mut self,
        kinds: &[Kind],
        body: impl Fn(&Context, &[Value]) -> Result<Value, Error> + Send + Sync + 'static,
    ) -> Self {
        let body: Arc<OnValues> = Arc::new(body);
        kinds.iter().for_each(|kind| self.set(*kind, body.clone()));
        self
    }

    /// Runs `body` for every kind that has no function of its own. This is the
    /// `*` of DTL 6.0.
    pub fn on_any(
        mut self,
        body: impl Fn(&Context, &[Value]) -> Result<Value, Error> + Send + Sync + 'static,
    ) -> Self {
        self.any = Some(Arc::new(body));
        self
    }

    /// Runs `body` with the arguments before they are evaluated, so that it can
    /// decide which to evaluate. The kind is not known yet, so this is used
    /// instead of any other function.
    pub fn lazy(
        mut self,
        body: impl Fn(&Context, &[Expr]) -> Result<Value, Error> + Send + Sync + 'static,
    ) -> Self {
        self.lazy = Some(Arc::new(body));
        self
    }

    pub fn documented(mut self, syntax: &str, returns: &str, description: &str) -> Self {
        self.syntax = syntax.to_string();
        self.returns = returns.to_string();
        self.description = description.to_string();
        self
    }

    fn set(&mut self, kind: Kind, body: Arc<OnValues>) {
        match self.by_kind.iter_mut().find(|(known, _)| *known == kind) {
            Some(entry) => entry.1 = body,
            None => self.by_kind.push((kind, body)),
        }
    }

    /// Adds another helper's functions to this one, replacing those for the
    /// same kinds and keeping the rest.
    fn extend(&mut self, other: Helper) {
        for name in other.names {
            if !self.names.contains(&name) {
                self.names.push(name);
            }
        }
        other.by_kind.into_iter().for_each(|(kind, body)| self.set(kind, body));
        self.any = other.any.or(self.any.take());
        self.lazy = other.lazy.or(self.lazy.take());
        if !other.syntax.is_empty() {
            self.syntax = other.syntax;
            self.returns = other.returns;
            self.description = other.description;
            self.examples = other.examples;
        }
    }
}
