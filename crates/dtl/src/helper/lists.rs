//! Helpers for lists, and for treating lists as sets.

use super::args::{arg, bounds, optional, text_or_undefined};
use super::Helper;
use crate::expression::position;
use crate::run::Context;
use crate::Error;
use dtl_values::{equal, to_json, Array, Coercer, Kind, Object, Value};
use std::collections::HashSet;

pub fn helpers() -> Vec<Helper> {
    vec![
        Helper::new(&["reverse"])
            .on(Kind::Array, |_, args| {
                let mut items: Vec<Value> = list(&args[0]).iter().collect();
                items.reverse();
                Ok(items.into())
            })
            .on(Kind::Text, |context, args| {
                let text = context.text(&args[0])?;
                Ok(text_or_undefined(text.map(|text| text.chars().rev().collect::<String>())))
            }),
        Helper::new(&["join"])
            .on(Kind::Undefined, |_, _| Ok(Value::Undefined))
            .on(Kind::Array, join),
        Helper::new(&["slice"])
            .on(Kind::Array, |context, args| {
                slice(&args[0], context.whole(&arg(args, 1))?, context.whole(&arg(args, 2))?)
            })
            .on(Kind::Bytes, |context, args| {
                let Value::Bytes(bytes) = &args[0] else { return Ok(Value::Undefined) };
                let (start, end) = (context.whole(&arg(args, 1))?, context.whole(&arg(args, 2))?);
                Ok(Value::bytes(&bytes[bounds(start, end, bytes.len())]))
            }),
        Helper::new(&["head"])
            .on(Kind::Array, |context, args| slice(&args[0], None, context.whole(&arg(args, 1))?)),
        Helper::new(&["tail"]).on(Kind::Array, |context, args| {
            let length = list(&args[0]).len() as i64;
            let start = context.whole(&arg(args, 1))?.map(|count| (length - count).max(0));
            slice(&args[0], start, None)
        }),
        Helper::new(&["segment"]).on(Kind::Array, segment),
        Helper::new(&["extract"]).on(Kind::Array, extract_items).on(Kind::Object, extract_fields),
        Helper::new(&["member", "E", "\u{2208}"]).on(Kind::Array, |_, args| {
            let is_match = |item| equal(&item, &arg(args, 1), Coercer::default());
            Ok(list(&args[0]).iter().any(|item| is_match(item) == Ok(true)).into())
        }),
        Helper::new(&["union", "u", "\u{222a}"]).on(Kind::Array, |context, args| {
            let mut seen = HashSet::new();
            let items = args.iter().map(|arg| context.coercer().array(arg)).collect::<Vec<_>>();
            let items = items.iter().flat_map(|items| items.iter());
            Ok(Value::Array(items.filter(|item| seen.insert(identity(item))).collect()))
        }),
        Helper::new(&["intersection", "n", "\u{2229}"]).on(Kind::Array, |context, args| {
            let first = identities(&list(&args[0]));
            let second = context.coercer().array(&arg(args, 1));
            Ok(Value::Array(second.iter().filter(|item| first.contains(&identity(item))).collect()))
        }),
        Helper::new(&["difference", "diff", "\\", "\u{2216}"]).on(Kind::Array, |context, args| {
            let removed = identities(&context.coercer().array(&arg(args, 1)));
            let items = list(&args[0]);
            Ok(Value::Array(
                items.iter().filter(|item| !removed.contains(&identity(item))).collect(),
            ))
        }),
        Helper::new(&["subset", "c", "\u{2282}", "\u{2286}"]).on(Kind::Array, |context, args| {
            let all = identities(&list(&args[0]));
            let part = context.coercer().array(&arg(args, 1));
            let result = part.iter().all(|item| all.contains(&identity(&item)));
            Ok(result.into())
        }),
    ]
}

/// The list in a value that is known to be one.
fn list(value: &Value) -> Array {
    Coercer::default().array(value)
}

/// What makes two items of a set the same: their text, or their JSON for items
/// that have no text. So `1` and `"1"` are the same item.
fn identity(value: &Value) -> String {
    match Coercer::default().text(value).map(|text| text.usable()) {
        Ok(Some(text)) => format!("text {text}"),
        _ => format!("json {:?}", to_json(value).map(|json| json.to_string())),
    }
}

fn identities(items: &Array) -> HashSet<String> {
    items.iter().map(|item| identity(&item)).collect()
}

fn slice(items: &Value, start: Option<i64>, end: Option<i64>) -> Result<Value, Error> {
    let items = list(items);
    let range = bounds(start, end, items.len());
    Ok(Value::Array(items.iter().skip(range.start).take(range.len()).collect()))
}

fn join(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let separator = match optional(args, 1) {
        None => ",".into(),
        Some(separator) => context.text(separator)?.unwrap_or_default(),
    };
    let items: Vec<Value> = list(&args[0]).iter().collect();
    Ok(text_or_undefined(context.join(&items, &separator)?))
}

/// Splits a list into groups. `start` and `stop` are the first and last
/// positions to include.
fn segment(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let items = list(&args[0]);
    let start = context.whole(&arg(args, 2))?.unwrap_or(0);
    let stop = context.whole(&arg(args, 3))?.filter(|stop| *stop != 0);
    let range = bounds(Some(start), stop.map(|stop| stop.saturating_add(1)), items.len());
    let size = context.number(&arg(args, 1))?.and_then(|size| size.ceiling().to_i64());
    let size = size.filter(|size| *size > 0).unwrap_or(i64::MAX) as usize;
    let items: Vec<Value> = items.iter().skip(range.start).take(range.len()).collect();
    Ok(Value::Array(items.chunks(size).map(|group| Value::from(group.to_vec())).collect()))
}

/// The keys given as arguments, some of which may be lists of keys.
fn keys(args: &[Value]) -> impl Iterator<Item = Value> + '_ {
    args.iter().skip(1).flat_map(|arg| Coercer::default().array(arg).iter().collect::<Vec<_>>())
}

fn extract_items(_: &Context, args: &[Value]) -> Result<Value, Error> {
    let items = list(&args[0]);
    let item = |key: Value| position(&key, items.len()).and_then(|at| items.get(at));
    Ok(Value::Array(keys(args).map(|key| item(key).unwrap_or_default()).collect()))
}

fn extract_fields(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let Value::Object(fields) = &args[0] else { return Ok(Value::Undefined) };
    let mut found = Vec::new();
    for key in keys(args) {
        if let Some(key) = context.text(&key)? {
            found.push((key.clone(), fields.get(&key).unwrap_or_default()));
        }
    }
    Ok(Value::Object(found.into_iter().collect::<Object>()))
}
