//! Equality and order.

use crate::{Coerced, Coercer, CoercionError, Value};
use std::cmp::Ordering;

/// `left == right`. The right side is coerced to the type of the left. Lists
/// and objects are compared by content, and only with their own kind.
pub fn equal(left: &Value, right: &Value, coercer: Coercer) -> Result<bool, CoercionError> {
    if left.is_missing() || right.is_missing() {
        return Ok(left.is_missing() && right.is_missing());
    }
    Ok(match left {
        Value::Number(left) => coercer.number(right)? == Coerced::Usable(left.clone()),
        Value::Text(left) => coercer.text(right)? == Coerced::Usable(left.clone()),
        Value::Bytes(left) => coercer.bytes(right)? == Coerced::Usable(left.clone()),
        Value::Boolean(left) => coercer.boolean(right)? == Coerced::Usable(*left),
        _ => identical(left, right),
    })
}

/// Whether two values have the same type and content, with no coercion. The
/// order of keys in an object does not matter.
fn identical(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Boolean(left), Value::Boolean(right)) => left == right,
        (Value::Number(left), Value::Number(right)) => left == right,
        (Value::Text(left), Value::Text(right)) => left == right,
        (Value::Bytes(left), Value::Bytes(right)) => left == right,
        (Value::Regex(left), Value::Regex(right)) => left == right,
        (Value::Array(left), Value::Array(right)) => {
            left.len() == right.len()
                && left.iter().zip(right.iter()).all(|(left, right)| identical(&left, &right))
        }
        (Value::Object(left), Value::Object(right)) => {
            left.len() == right.len()
                && left.iter().all(|(key, left)| {
                    right.get(&key).is_some_and(|right| identical(&left, &right))
                })
        }
        _ => left.is_missing() && right.is_missing(),
    }
}

/// `left <=> right`. The right side is coerced to the type of the left. Only
/// numbers and text have an order; anything else gives `None`.
pub fn compare(
    left: &Value,
    right: &Value,
    coercer: Coercer,
) -> Result<Option<Ordering>, CoercionError> {
    Ok(match left {
        Value::Number(left) => match coercer.number(right)? {
            Coerced::Usable(right) => Some(left.cmp(&right)),
            _ => None,
        },
        Value::Text(left) => match coercer.text(right)? {
            Coerced::Usable(right) => Some(text_order(left, &right)),
            _ => None,
        },
        _ => None,
    })
}

/// The order `sort()` uses when it is given no comparison: numbers, then text,
/// then everything else as it was, then missing values. Unlike [`compare`] it
/// can place any two values, and never coerces them.
pub fn default_order(left: &Value, right: &Value) -> Ordering {
    match (left, right) {
        (Value::Number(left), Value::Number(right)) => left.cmp(right),
        (Value::Text(left), Value::Text(right)) => text_order(left, right),
        _ => sort_group(left).cmp(&sort_group(right)),
    }
}

fn sort_group(value: &Value) -> u8 {
    match value {
        Value::Number(_) => 0,
        Value::Text(_) => 1,
        Value::Undefined | Value::Null => 3,
        _ => 2,
    }
}

/// Text is stored as UTF-8, where byte order is also code point order.
fn text_order(left: &str, right: &str) -> Ordering {
    left.cmp(right)
}
