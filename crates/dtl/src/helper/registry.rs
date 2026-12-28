//! Finding a helper, and choosing which of its functions to run.

use super::{builtin, Helper, OnValues};
use crate::run::Context;
use crate::Error;
use dtl_syntax::Expr;
use dtl_values::{Coerced, Coercer, CoercionError, Kind, Value};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone)]
pub(crate) struct Registry {
    by_name: HashMap<String, Arc<Helper>>,
}

impl Registry {
    pub fn builtin() -> Self {
        let mut registry = Registry { by_name: HashMap::new() };
        builtin().for_each(|helper| registry.add(helper));
        registry
    }

    /// Adds a helper. If its main name is taken, the existing helper gains the
    /// new functions, under all of its names.
    pub fn add(&mut self, helper: Helper) {
        let existing = helper.names.first().and_then(|name| self.by_name.get(name));
        let helper = match existing {
            Some(existing) => {
                let mut extended = Helper::clone(existing);
                extended.extend(helper);
                extended
            }
            None => helper,
        };
        let helper = Arc::new(helper);
        for name in &helper.names {
            self.by_name.insert(name.clone(), helper.clone());
        }
    }

    pub fn names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.by_name.keys().map(String::as_str).collect();
        names.sort_unstable();
        names
    }

    pub fn find(&self, name: &str) -> Option<&Arc<Helper>> {
        self.by_name.get(name)
    }
}

impl Context<'_> {
    pub(crate) fn call(&self, name: &str, args: &[Expr]) -> Result<Value, Error> {
        let helper = self.run.engine.helpers.find(name);
        let helper = helper.ok_or_else(|| Error::UnknownHelper(name.to_string()))?;
        if let Some(body) = &helper.lazy {
            return body(self, args);
        }
        self.run_helper(
            helper,
            args.iter().map(|arg| self.evaluate(arg)).collect::<Result<_, _>>()?,
        )
    }

    /// Calls a helper from Rust, as an expression would.
    pub(crate) fn call_with_values(&self, name: &str, args: Vec<Value>) -> Result<Value, Error> {
        let helper = self.run.engine.helpers.find(name);
        self.run_helper(helper.ok_or_else(|| Error::UnknownHelper(name.to_string()))?, args)
    }

    fn run_helper(&self, helper: &Helper, mut values: Vec<Value>) -> Result<Value, Error> {
        let context = Context { given: values.len(), ..*self };
        if values.is_empty() {
            values.push(Value::Undefined);
        }
        match helper.choose(&mut values[0], self.coercer())? {
            Some(body) => {
                // Its arguments must not come from input that could not be read.
                self.run.check_running()?;
                body(&context, &values)
            }
            None => Ok(Value::Undefined),
        }
    }
}

impl Helper {
    /// Chooses the function for a first argument:
    ///
    /// 1. the one for exactly its kind
    /// 2. the one for any kind
    /// 3. the first whose kind it can be coerced to, coercing it
    ///
    /// Gives `None` if there is no such function.
    fn choose(
        &self,
        first: &mut Value,
        coercer: Coercer,
    ) -> Result<Option<&Arc<OnValues>>, CoercionError> {
        let kind = if first.is_missing() { Kind::Undefined } else { first.kind() };
        let exact = self.by_kind.iter().find(|(known, _)| *known == kind).map(|(_, body)| body);
        if let Some(body) = exact.or(self.any.as_ref()) {
            return Ok(Some(body));
        }
        for (to, body) in &self.by_kind {
            if let Coerced::Usable(value) = Coercer::default().to_kind(first, *to)? {
                *first = value;
                return Ok(Some(body));
            }
        }
        match self.by_kind.first() {
            Some((to, _)) if coercer.tetchy && !first.is_missing() => {
                Err(CoercionError { from: kind, to: *to })
            }
            _ => Ok(None),
        }
    }
}
