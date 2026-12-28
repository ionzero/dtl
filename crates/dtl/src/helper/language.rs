//! The helpers that the language itself is defined in terms of: choosing,
//! converting, inspecting and transforming.

use super::Helper;
use crate::expression::append;
use crate::run::Context;
use crate::Error;
use dtl_syntax::Expr;
use dtl_values::bytes::Encoding;
use dtl_values::{Coercer, Kind, Regex, Value};
use std::sync::Arc;

/// Conversions that were asked for by name give `undefined` when they fail,
/// even in tetchy mode, so that they can be used to test a value.
const RELAXED: Coercer = Coercer { tetchy: false };

pub fn helpers() -> Vec<Helper> {
    vec![
        Helper::new(&["?"]).lazy(choose),
        Helper::new(&["&"]).on_any(append_all),
        Helper::new(&["num", "#"]).on_any(num),
        Helper::new(&["to_bytes"]).on_any(to_bytes),
        Helper::new(&["from_bytes"]).on_any(from_bytes),
        Helper::new(&["exists"]).on_any(|_, args| Ok((!first(args).is_missing()).into())),
        Helper::new(&["empty"]).on_any(|_, args| Ok(is_empty(&first(args)).into())),
        Helper::new(&["length"])
            .on_any(|_, args| Ok(Value::from(length(&first(args)).unwrap_or(1) as i64))),
        Helper::new(&["typeof"]).on_any(type_name),
        Helper::new(&["regex"]).on_each(&[Kind::Text, Kind::Regex], regex),
        Helper::new(&["transform", "^"]).on_any(transform),
    ]
}

fn first(args: &[Value]) -> Value {
    args.first().cloned().unwrap_or_default()
}

fn choose(context: &Context, args: &[Expr]) -> Result<Value, Error> {
    let evaluate =
        |at: usize| args.get(at).map_or(Ok(Value::Undefined), |arg| context.evaluate(arg));
    if evaluate(0)?.is_true() {
        evaluate(1)
    } else {
        evaluate(2)
    }
}

fn append_all(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let mut result = Value::Undefined;
    for arg in args {
        let nothing_yet = result.is_missing();
        result = context.run.check_size(append(result, arg, context.coercer())?)?;
        if result.is_missing() && !nothing_yet {
            break; // An unusable item spoils the whole result.
        }
    }
    Ok(result)
}

fn num(_: &Context, args: &[Value]) -> Result<Value, Error> {
    Ok(RELAXED.number(&first(args))?.usable().into())
}

fn encoding(args: &[Value]) -> Option<Encoding> {
    match args.get(1) {
        None | Some(Value::Undefined) => Some(Encoding::Utf8),
        Some(Value::Text(name)) => Encoding::named(name),
        _ => None,
    }
}

fn to_bytes(_: &Context, args: &[Value]) -> Result<Value, Error> {
    let bytes = match first(args) {
        Value::Text(text) => encoding(args).and_then(|encoding| encoding.to_bytes(&text)),
        other => RELAXED.bytes(&other)?.usable().map(|bytes| bytes.to_vec()),
    };
    Ok(bytes.map_or(Value::Undefined, Value::bytes))
}

fn from_bytes(_: &Context, args: &[Value]) -> Result<Value, Error> {
    let bytes = match first(args) {
        Value::Text(_) => None,
        other => RELAXED.bytes(&other)?.usable(),
    };
    let text = bytes.and_then(|bytes| encoding(args)?.to_text(&bytes));
    Ok(text.map_or(Value::Undefined, Value::text))
}

/// The size of anything that has one. A missing value has size 0.
fn length(value: &Value) -> Option<usize> {
    match value {
        Value::Undefined | Value::Null => Some(0),
        Value::Text(text) => Some(text.chars().count()),
        Value::Bytes(bytes) => Some(bytes.len()),
        Value::Array(items) => Some(items.len()),
        Value::Object(fields) => Some(fields.len()),
        Value::Boolean(_) | Value::Number(_) | Value::Regex(_) => None,
    }
}

pub(super) fn is_empty(value: &Value) -> bool {
    length(value) == Some(0)
}

fn type_name(_: &Context, args: &[Value]) -> Result<Value, Error> {
    let kind = first(args).kind();
    let kind = if kind == Kind::Null { Kind::Undefined } else { kind };
    Ok(Value::text(kind.to_string()))
}

fn regex(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let pattern = match first(args) {
        Value::Text(pattern) => pattern.to_string(),
        Value::Regex(regex) if args.len() == 1 => return Ok(Value::Regex(regex)),
        Value::Regex(regex) => regex.pattern.clone(),
        _ => return Ok(Value::Undefined),
    };
    let flags = match args.get(1) {
        Some(Value::Text(flags)) => flags.to_string(),
        _ => String::new(),
    };
    match context.run.engine.regex(&pattern, &flags) {
        Ok(_) => Ok(Value::Regex(Arc::new(Regex { pattern, flags }))),
        Err(Error::Regex { .. }) => Ok(Value::Undefined),
        Err(other) => Err(other),
    }
}

fn transform(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let name = match args.get(2) {
        Some(Value::Text(name)) => Some(&**name),
        _ => None,
    };
    match (first(args), args.get(1)) {
        // `transform('name')` works on the current input.
        (Value::Text(only), None) => context.transform(context.input().clone(), &Value::Text(only)),
        (_, None) => Ok(Value::Undefined),
        (input, Some(transform)) => context.transform_with(input, transform, name),
    }
}
