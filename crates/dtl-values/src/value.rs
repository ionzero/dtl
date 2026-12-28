use crate::{Array, Number, Object};
use std::fmt;
use std::sync::Arc;

/// Any DTL value. Copying one is cheap: large contents are shared, and never
/// change once created.
#[derive(Debug, Clone, Default)]
pub enum Value {
    #[default]
    Undefined,
    Null,
    Boolean(bool),
    Number(Number),
    Text(Arc<str>),
    Bytes(Arc<[u8]>),
    Array(Array),
    Object(Object),
    Regex(Arc<Regex>),
}

/// What `Value::size()` counts for a value besides its contents.
pub const VALUE_SIZE: usize = 16;

/// A regex as written. It is compiled where it is used.
#[derive(Debug, PartialEq, Eq)]
pub struct Regex {
    pub pattern: String,
    pub flags: String,
}

/// The name of a type, as shown to people.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Undefined,
    Null,
    Boolean,
    Number,
    Text,
    Bytes,
    Array,
    Object,
    Regex,
}

impl Value {
    pub fn kind(&self) -> Kind {
        match self {
            Value::Undefined => Kind::Undefined,
            Value::Null => Kind::Null,
            Value::Boolean(_) => Kind::Boolean,
            Value::Number(_) => Kind::Number,
            Value::Text(_) => Kind::Text,
            Value::Bytes(_) => Kind::Bytes,
            Value::Array(_) => Kind::Array,
            Value::Object(_) => Kind::Object,
            Value::Regex(_) => Kind::Regex,
        }
    }

    /// Whether there is no value here. Null in data counts as missing.
    pub fn is_missing(&self) -> bool {
        matches!(self, Value::Undefined | Value::Null)
    }

    /// Whether a condition treats this value as true. Only missing values,
    /// `false`, zero and empty text are false.
    pub fn is_true(&self) -> bool {
        match self {
            Value::Undefined | Value::Null => false,
            Value::Boolean(value) => *value,
            Value::Number(number) => !number.is_zero(),
            Value::Text(text) => !text.is_empty(),
            Value::Bytes(_) | Value::Array(_) | Value::Object(_) | Value::Regex(_) => true,
        }
    }

    /// How many levels of lists and objects are inside this value. Freeing or
    /// comparing data uses the stack at every level, so callers limit this.
    pub fn depth(&self) -> usize {
        match self {
            Value::Array(items) => items.inside().depth,
            Value::Object(fields) => fields.inside().depth,
            _ => 0,
        }
    }

    /// Whether all of this value is here, and none of it is still with the host.
    pub fn is_complete(&self) -> bool {
        match self {
            Value::Array(items) => !items.inside().has_remote,
            Value::Object(fields) => !fields.inside().has_remote,
            _ => true,
        }
    }

    /// Roughly how many bytes a complete copy of this value would take: its text
    /// and bytes, and a fixed amount for each value. Something that is used
    /// twice counts twice, although it is stored once. Data that is still with the
    /// host takes no space here.
    pub fn size(&self) -> usize {
        VALUE_SIZE.saturating_add(match self {
            Value::Text(text) => text.len(),
            Value::Bytes(bytes) => bytes.len(),
            Value::Array(items) => items.inside().size,
            Value::Object(fields) => fields.inside().size,
            _ => 0,
        })
    }

    pub fn text(text: impl Into<Arc<str>>) -> Self {
        Value::Text(text.into())
    }

    pub fn bytes(bytes: impl Into<Arc<[u8]>>) -> Self {
        Value::Bytes(bytes.into())
    }
}

/// A calculation without an answer is `undefined`.
impl From<Option<Number>> for Value {
    fn from(number: Option<Number>) -> Self {
        number.map_or(Value::Undefined, Value::Number)
    }
}

impl From<i64> for Value {
    fn from(number: i64) -> Self {
        Value::Number(number.into())
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Value::Boolean(value)
    }
}

impl From<Vec<Value>> for Value {
    fn from(items: Vec<Value>) -> Self {
        Value::Array(items.into())
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Kind::Undefined => "undefined",
            Kind::Null => "null",
            Kind::Boolean => "boolean",
            Kind::Number => "number",
            Kind::Text => "string",
            Kind::Bytes => "bytes",
            Kind::Array => "array",
            Kind::Object => "object",
            Kind::Regex => "regex",
        })
    }
}
