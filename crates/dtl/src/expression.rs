//! Working out the value of an expression.

use crate::run::Context;
use crate::Error;
use dtl_syntax::ast::{Expr, Key, Op, Step};
use dtl_values::{compare, equal, Coerced, Coercer, CoercionError, Number, Object, Regex, Value};
use std::cmp::Ordering;
use std::sync::Arc;

impl Context<'_> {
    pub fn evaluate(&self, expr: &Expr) -> Result<Value, Error> {
        self.run.check_running()?;
        Ok(match expr {
            Expr::Undefined => Value::Undefined,
            Expr::Boolean { value } => Value::Boolean(*value),
            Expr::Number { value } => {
                Number::from_digits(value.negative, value.radix, &value.digits).into()
            }
            Expr::Text { value } => Value::Text(value.clone()),
            Expr::Regex { pattern, flags } => {
                self.run.engine.regex(pattern, flags)?;
                Value::Regex(Arc::new(Regex { pattern: pattern.clone(), flags: flags.clone() }))
            }
            Expr::Variable { internal: false, path } => {
                self.follow(&self.scope.input, path, "$")?
            }
            Expr::Variable { internal: true, path } => {
                self.follow(&self.internal(path), path, "@")?
            }
            Expr::Access { target, path } => {
                let target = self.evaluate(target)?;
                self.follow(&target, path, "(...)")?
            }
            Expr::Chain { first, rest } => self.chain(first, rest)?,
            Expr::Power { base, exponent } => self.power(base, exponent)?,
            Expr::Not { value } => Value::Boolean(!self.evaluate(value)?.is_true()),
            Expr::Range { start, end, step } => self.range(start, end, step.as_deref())?,
            Expr::Array { items } => {
                self.collect(items.iter().map(|item| self.evaluate(item)))?.into()
            }
            Expr::Pair { key, value } => {
                Value::from(vec![self.evaluate(key)?, self.evaluate(value)?])
            }
            Expr::Object { entries } => self.run.check_size(self.object(entries)?)?,
            Expr::Call { name, args } => self.run.check_size(self.call(name, args)?)?,
        })
    }

    /// The object that `@` stands for. `@timezone` is always there, but only if it is
    /// asked for by name.
    fn internal(&self, path: &[Key]) -> Value {
        let named = self.scope.internal.iter();
        let mut fields: Object =
            named.map(|(name, value)| (Arc::from(*name), value.clone())).collect();
        match path.first() {
            Some(Key::Name(name)) if **name == *"timezone" => {
                fields.extend([(name.clone(), self.default_zone())]);
            }
            _ => {}
        }
        Value::Object(fields)
    }

    fn chain(&self, first: &Expr, rest: &[Step]) -> Result<Value, Error> {
        let mut left = self.evaluate(first)?;
        for Step { op, value } in rest {
            left = match op {
                // The right side runs only if the left does not decide.
                Op::And if !left.is_true() => left,
                Op::Or if left.is_true() => left,
                Op::And | Op::Or => self.evaluate(value)?,
                op => {
                    let result = self.operate(*op, left, self.evaluate(value)?)?;
                    self.run.check_size(result)?
                }
            };
        }
        Ok(left)
    }
}

// ---- Paths, such as `$list[-1].name` ----

impl Context<'_> {
    /// Reads the value at `path`, starting from `start`. `root` is how the
    /// start is written, for error messages.
    fn follow(&self, start: &Value, path: &[Key], root: &str) -> Result<Value, Error> {
        let mut keys = Vec::with_capacity(path.len());
        for key in path {
            match key {
                Key::Name(name) => keys.push(Value::Text(name.clone())),
                Key::Computed(expr) => add_computed(self.evaluate(expr)?, &mut keys),
            }
        }
        let mut current = start.clone();
        for (position, key) in keys.iter().enumerate() {
            let is_container = matches!(current, Value::Object(_) | Value::Array(_));
            if position > 0 && !is_container && self.coercer().tetchy {
                return Err(Error::MissingPath { path: describe(root, &keys[..position]) });
            }
            current = self.step(&current, key)?;
        }
        // Null in data reads as undefined.
        Ok(if current.is_missing() { Value::Undefined } else { current })
    }

    fn step(&self, current: &Value, key: &Value) -> Result<Value, Error> {
        let found = match current {
            Value::Object(fields) => match self.coercer().text(key)? {
                Coerced::Usable(name) => fields.get(&name),
                _ => None,
            },
            Value::Array(items) => position(key, items.len()).and_then(|at| items.get(at)),
            Value::Bytes(bytes) => {
                position(key, bytes.len()).map(|at| Value::from(i64::from(bytes[at])))
            }
            _ => None,
        };
        Ok(found.unwrap_or_default())
    }
}

/// A computed key can be a list of keys to follow in turn. A list of one text
/// is a written path, so `$[['a.b']]` reads the same value as `$a.b`.
fn add_computed(key: Value, keys: &mut Vec<Value>) {
    match key {
        Value::Array(list) => match (list.len(), list.get(0)) {
            (1, Some(Value::Text(path))) => keys.extend(split_path(&path).map(Value::text)),
            _ => keys.extend(list.iter()),
        },
        key => keys.push(key),
    }
}

/// Splits at dots, except those written as `\.`. Text with two dots in a row
/// cannot be a path, so it is a single key.
pub(crate) fn split_path(path: &str) -> impl Iterator<Item = String> + '_ {
    if path.contains("..") {
        return vec![path.to_string()].into_iter();
    }
    const ESCAPED: &str = "\u{0}";
    let marked = path.replace("\\.", ESCAPED);
    marked.split('.').map(|part| part.replace(ESCAPED, ".")).collect::<Vec<_>>().into_iter()
}

/// Turns a key into a position in a list. Negative keys count from the end.
pub(crate) fn position(key: &Value, length: usize) -> Option<usize> {
    let index = match key {
        Value::Number(number) => number.to_i64()?,
        Value::Text(text) => text.parse().ok()?,
        _ => return None,
    };
    let index = if index < 0 { index + length as i64 } else { index };
    usize::try_from(index).ok().filter(|index| *index < length)
}

fn describe(root: &str, keys: &[Value]) -> String {
    let relaxed = dtl_values::Coercer::default();
    let names = keys.iter().map(|key| match relaxed.text(key) {
        Ok(Coerced::Usable(name)) => name.to_string(),
        _ => "?".to_string(),
    });
    format!("{root}{}", names.collect::<Vec<_>>().join("."))
}

// ---- Operators ----

type Calculation = fn(&Number, &Number) -> Option<Number>;

impl Context<'_> {
    fn operate(&self, op: Op, left: Value, right: Value) -> Result<Value, Error> {
        let coercer = self.coercer();
        let ordered = |accept: fn(Ordering) -> bool| -> Result<Value, Error> {
            Ok(compare(&left, &right, coercer)?.map_or(Value::Undefined, |o| accept(o).into()))
        };
        Ok(match op {
            Op::Equal => equal(&left, &right, coercer)?.into(),
            Op::NotEqual => (!equal(&left, &right, coercer)?).into(),
            Op::Less => ordered(Ordering::is_lt)?,
            Op::Greater => ordered(Ordering::is_gt)?,
            Op::LessOrEqual => ordered(Ordering::is_le)?,
            Op::GreaterOrEqual => ordered(Ordering::is_ge)?,
            Op::Compare => compare(&left, &right, coercer)?
                .map_or(Value::Undefined, |order| Value::from(order as i64)),
            Op::Matches => self.matches(&left, &right)?,
            Op::Append => append(left, &right, coercer)?,
            Op::Add => add(&left, &right, coercer)?,
            Op::Subtract => calculate(Number::subtract, &left, &right, coercer)?,
            Op::Multiply => calculate(Number::multiply, &left, &right, coercer)?,
            Op::Divide => calculate(Number::divide, &left, &right, coercer)?,
            Op::Remainder => calculate(Number::remainder, &left, &right, coercer)?,
            Op::And | Op::Or => unreachable!("handled before the right side is evaluated"),
        })
    }

    fn power(&self, base: &Expr, exponent: &Expr) -> Result<Value, Error> {
        let (base, exponent) = (self.evaluate(base)?, self.evaluate(exponent)?);
        Ok(calculate(Number::power, &base, &exponent, self.coercer())?)
    }

    fn matches(&self, left: &Value, right: &Value) -> Result<Value, Error> {
        let (Coerced::Usable(text), Value::Regex(regex)) = (self.coercer().text(left)?, right)
        else {
            return Ok(Value::Undefined);
        };
        let regex = self.run.engine.regex(&regex.pattern, &regex.flags)?;
        Ok(regex.is_match(self.run, &text)?.into())
    }
}

/// Every arithmetic operator except `+`: both sides must be numbers.
fn calculate(
    calculation: Calculation,
    left: &Value,
    right: &Value,
    coercer: Coercer,
) -> Result<Value, CoercionError> {
    Ok(match (coercer.number(left)?, coercer.number(right)?) {
        (Coerced::Usable(left), Coerced::Usable(right)) => calculation(&left, &right).into(),
        _ => Value::Undefined,
    })
}

/// `+` skips a missing value, but not one that is present and unusable.
fn add(left: &Value, right: &Value, coercer: Coercer) -> Result<Value, CoercionError> {
    Ok(match (coercer.number(left)?, coercer.number(right)?) {
        (Coerced::Usable(left), Coerced::Usable(right)) => left.add(&right).into(),
        (Coerced::Usable(only), Coerced::Missing) | (Coerced::Missing, Coerced::Usable(only)) => {
            Value::Number(only)
        }
        _ => Value::Undefined,
    })
}

/// `&` and `&()`. The type of the left side decides how the right is added,
/// and a missing value on either side is skipped.
pub(crate) fn append(left: Value, right: &Value, coercer: Coercer) -> Result<Value, CoercionError> {
    if left.is_missing() {
        return Ok(right.clone());
    }
    if right.is_missing() {
        return Ok(left);
    }
    Ok(match left {
        Value::Array(mut items) => {
            match right {
                Value::Array(more) => items.extend(more.iter()),
                single => items.extend([single.clone()]),
            }
            Value::Array(items)
        }
        Value::Object(mut fields) => {
            match right {
                // Text adds a key whose value is that text.
                Value::Text(key) => fields.extend([(key.clone(), right.clone())]),
                _ => match coercer.object(right)? {
                    Coerced::Usable(more) => fields.extend(more.iter()),
                    _ => return Ok(Value::Undefined),
                },
            }
            Value::Object(fields)
        }
        Value::Bytes(bytes) => match coercer.bytes(right)? {
            Coerced::Usable(more) => Value::bytes([&*bytes, &*more].concat()),
            _ => Value::Undefined,
        },
        left => match (coercer.text(&left)?, coercer.text(right)?) {
            (Coerced::Usable(left), Coerced::Usable(right)) => {
                Value::text([&*left, &*right].concat())
            }
            _ => Value::Undefined,
        },
    })
}

// ---- Ranges and objects ----

/// Keeps `1..1e12` from exhausting memory.
const MAX_RANGE: usize = 1_000_000;

impl Context<'_> {
    /// Counts up or down from `start` to `end`. The step is a distance, so its
    /// sign is ignored, and a missing or zero step counts as 1.
    fn range(&self, start: &Expr, end: &Expr, step: Option<&Expr>) -> Result<Value, Error> {
        let number = |expr: &Expr| Ok::<_, Error>(self.coercer().number(&self.evaluate(expr)?)?);
        let (Coerced::Usable(start), Coerced::Usable(end)) = (number(start)?, number(end)?) else {
            return Ok(Value::from(vec![]));
        };
        let step = match step.map(number).transpose()? {
            None | Some(Coerced::Missing) => Number::from(1),
            Some(Coerced::Usable(step)) if step.is_zero() => Number::from(1),
            Some(Coerced::Usable(step)) if step.is_negative() => step.negate(),
            Some(Coerced::Usable(step)) => step,
            Some(Coerced::Unusable) => return Ok(Value::from(vec![])),
        };
        let down = start > end;
        let mut items = Vec::new();
        let mut current = Some(start);
        while let Some(number) = current {
            if if down { number < end } else { number > end } {
                break;
            }
            if items.len() >= MAX_RANGE {
                return Err(Error::RangeTooLong { limit: MAX_RANGE });
            }
            current = if down { number.subtract(&step) } else { number.add(&step) };
            items.push(Value::Number(number));
        }
        Ok(items.into())
    }

    /// Builds an object from pairs, and from lists of pairs.
    fn object(&self, entries: &[Expr]) -> Result<Value, Error> {
        let mut fields: Vec<(Arc<str>, Value)> = Vec::new();
        for entry in entries {
            let Value::Array(entry) = self.evaluate(entry)? else { continue };
            if matches!(entry.get(0), Some(Value::Array(_))) {
                for pair in entry.iter() {
                    fields.extend(self.field(&pair)?);
                }
            } else {
                fields.extend(self.field(&Value::Array(entry))?);
            }
        }
        Ok(Value::Object(fields.into_iter().collect::<Object>()))
    }

    /// Reads a `(key value)` pair. One without a usable key is left out.
    fn field(&self, pair: &Value) -> Result<Option<(Arc<str>, Value)>, Error> {
        let Value::Array(pair) = pair else { return Ok(None) };
        let key = self.coercer().text(&pair.get(0).unwrap_or_default())?;
        let value = pair.get(1).unwrap_or_default();
        Ok(if let Coerced::Usable(key) = key { Some((key, value)) } else { None })
    }
}
