//! Running transforms: finding the right one, then filling in its output.

use crate::run::{Context, Internal, Run, Scope};
use crate::Error;
use dtl_values::Value;

/// How deeply lists and objects may be nested in a result.
pub const MAX_DATA_DEPTH: usize = 500;

impl Run<'_> {
    /// Runs the outermost transform.
    pub fn start(
        &self,
        input: &Value,
        transforms: &Value,
        name: Option<&str>,
    ) -> Result<Value, Error> {
        let transforms = match transforms {
            // A string on its own is the whole transform.
            Value::Text(_) if name.is_none() => {
                Value::Object([("out".into(), transforms.clone())].into_iter().collect())
            }
            other => other.clone(),
        };
        let scope = Scope { input: input.clone(), internal: Internal::new(), transforms };
        let transforms = scope.transforms.clone();
        self.finish(&self.transform(scope, &transforms, name)?)
    }

    /// Runs `transform`, which may be text naming one of the transforms in
    /// `scope`, or a new set of transforms to use instead.
    pub fn transform(
        &self,
        mut scope: Scope,
        transform: &Value,
        name: Option<&str>,
    ) -> Result<Value, Error> {
        let name = match (transform, name) {
            (Value::Text(text), None) => Some(&**text),
            _ => {
                scope.transforms = transform.clone();
                name
            }
        };
        self.nested(|| {
            let found = self.find(&scope.transforms, name)?;
            self.fill(&scope, &found)
        })
    }

    /// Does the work of a transform inside those that are running already, and checks that
    /// neither they nor the result are nested too deep.
    pub fn nested(&self, work: impl FnOnce() -> Result<Value, Error>) -> Result<Value, Error> {
        self.check_running()?;
        let limit = self.settings.depth;
        if self.depth.get() >= limit {
            return Err(Error::TooDeep { limit });
        }
        self.depth.set(self.depth.get() + 1);
        let result = work();
        self.depth.set(self.depth.get() - 1);
        match result {
            Ok(value) if value.depth() > MAX_DATA_DEPTH => {
                Err(Error::TooDeep { limit: MAX_DATA_DEPTH })
            }
            result => result,
        }
    }

    pub fn find(&self, transforms: &Value, name: Option<&str>) -> Result<Value, Error> {
        let Some(name) = name else {
            return Ok(match transforms {
                Value::Object(named) => named.get("out").unwrap_or_else(|| transforms.clone()),
                other => other.clone(),
            });
        };
        if dtl_syntax::extract(name).is_some() {
            return Ok(Value::text(name));
        }
        let name = name.strip_prefix('$').unwrap_or(name);
        if let Value::Object(named) = transforms {
            if let Some(found) = named.get(name) {
                return Ok(found);
            }
        }
        // The name may be a path into the transforms, such as `parts.header`.
        // Text that cannot be a path names nothing.
        let Ok(path) = self.desk.parse(&format!("${name}")) else {
            return Ok(Value::Undefined);
        };
        let scope = Scope {
            input: transforms.clone(),
            internal: Internal::new(),
            transforms: Value::Undefined,
        };
        Context { run: self, scope: &scope, given: 0 }.evaluate(&path.tree)
    }

    /// Copies a transform, replacing each `(: ... :)` with its result.
    pub fn fill(&self, scope: &Scope, transform: &Value) -> Result<Value, Error> {
        match transform {
            Value::Text(text) => match dtl_syntax::extract(text) {
                Some(source) => {
                    let expression = self.desk.parse(source)?;
                    Context { run: self, scope, given: 0 }.evaluate(&expression.tree)
                }
                None => Ok(transform.clone()),
            },
            Value::Array(items) => {
                let filled = items.iter().map(|item| self.fill(scope, &item));
                Ok(Context { run: self, scope, given: 0 }.collect(filled)?.into())
            }
            Value::Object(fields) => {
                let filled = fields.iter().map(|(_, field)| self.fill(scope, &field));
                let filled = Context { run: self, scope, given: 0 }.collect(filled)?;
                Ok(Value::Object(fields.keys().zip(filled).collect()))
            }
            other => Ok(other.clone()),
        }
    }
}
