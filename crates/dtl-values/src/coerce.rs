//! Turning a value into the type an operator or helper needs.
//!
//! This is the only place that decides what can become what, and the only
//! place where tetchy mode reacts to a value that cannot.

use crate::bytes::Encoding;
use crate::{Array, Kind, Number, Object, Value};
use std::fmt;
use std::sync::Arc;

/// What came of a coercion. Missing and unusable are kept apart because some
/// operators skip a missing value, but none may skip an unusable one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Coerced<T> {
    Usable(T),
    Missing,
    Unusable,
}

impl<T> Coerced<T> {
    pub fn map<U>(self, change: impl FnOnce(T) -> U) -> Coerced<U> {
        match self {
            Coerced::Usable(value) => Coerced::Usable(change(value)),
            Coerced::Missing => Coerced::Missing,
            Coerced::Unusable => Coerced::Unusable,
        }
    }

    /// The value, if there is a usable one.
    pub fn usable(self) -> Option<T> {
        if let Coerced::Usable(value) = self {
            Some(value)
        } else {
            None
        }
    }
}

/// In tetchy mode, a value that is present but unusable stops the transform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoercionError {
    pub from: Kind,
    pub to: Kind,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Coercer {
    pub tetchy: bool,
}

type Outcome<T> = Result<Coerced<T>, CoercionError>;

impl Coercer {
    /// The same answer as `num()`.
    pub fn number(self, value: &Value) -> Outcome<Number> {
        let number = match value {
            Value::Number(number) => Some(number.clone()),
            Value::Text(text) => Number::parse(text),
            _ => None,
        };
        self.outcome(value, Kind::Number, number)
    }

    /// For bytes, the same answer as `from_bytes()`.
    pub fn text(self, value: &Value) -> Outcome<Arc<str>> {
        let text = match value {
            Value::Text(text) => Some(text.clone()),
            Value::Number(number) => Some(number.to_string().into()),
            Value::Boolean(value) => Some(value.to_string().into()),
            Value::Bytes(bytes) => Encoding::Utf8.to_text(bytes).map(Arc::from),
            _ => None,
        };
        self.outcome(value, Kind::Text, text)
    }

    /// The same answer as `to_bytes()`.
    pub fn bytes(self, value: &Value) -> Outcome<Arc<[u8]>> {
        let bytes = match value {
            Value::Bytes(bytes) => Some(bytes.clone()),
            Value::Text(text) => Some(Arc::from(text.as_bytes())),
            Value::Array(items) => items.iter().map(byte).collect::<Option<Arc<[u8]>>>(),
            _ => None,
        };
        self.outcome(value, Kind::Bytes, bytes)
    }

    pub fn boolean(self, value: &Value) -> Outcome<bool> {
        let boolean = if let Value::Boolean(value) = value { Some(*value) } else { None };
        self.outcome(value, Kind::Boolean, boolean)
    }

    /// Bytes become a list of numbers, any other single value a list of one, and
    /// a missing value an empty list, so this always succeeds.
    pub fn array(self, value: &Value) -> Array {
        match value {
            Value::Array(items) => items.clone(),
            missing if missing.is_missing() => Array::default(),
            Value::Bytes(bytes) => bytes.iter().map(|byte| Value::from(i64::from(*byte))).collect(),
            single => Array::from(vec![single.clone()]),
        }
    }

    /// A missing value becomes an empty object.
    pub fn object(self, value: &Value) -> Outcome<Object> {
        let object = match value {
            Value::Object(fields) => Some(fields.clone()),
            missing if missing.is_missing() => return Ok(Coerced::Usable(Object::default())),
            _ => None,
        };
        self.outcome(value, Kind::Object, object)
    }

    /// Coerces to whichever type `to` names.
    pub fn to_kind(self, value: &Value, to: Kind) -> Outcome<Value> {
        Ok(match to {
            Kind::Number => self.number(value)?.map(Value::Number),
            Kind::Text => self.text(value)?.map(Value::Text),
            Kind::Bytes => self.bytes(value)?.map(Value::Bytes),
            Kind::Boolean => self.boolean(value)?.map(Value::Boolean),
            Kind::Array => Coerced::Usable(Value::Array(self.array(value))),
            Kind::Object => self.object(value)?.map(Value::Object),
            Kind::Undefined | Kind::Null | Kind::Regex => Coerced::Unusable,
        })
    }

    fn outcome<T>(self, value: &Value, to: Kind, result: Option<T>) -> Outcome<T> {
        match result {
            Some(result) => Ok(Coerced::Usable(result)),
            None if value.is_missing() => Ok(Coerced::Missing),
            None if self.tetchy => Err(CoercionError { from: value.kind(), to }),
            None => Ok(Coerced::Unusable),
        }
    }
}

fn byte(value: Value) -> Option<u8> {
    let Value::Number(number) = value else { return None };
    number.to_i64().and_then(|number| u8::try_from(number).ok())
}

impl fmt::Display for CoercionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "cannot use this {} value as {}", self.from, self.to)
    }
}

impl std::error::Error for CoercionError {}
