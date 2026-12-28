//! Helpers for objects, and for turning nested data into flat data and back.

use super::args::{arg, optional};
use super::pattern::Search;
use super::tree::Tree;
use super::Helper;
use crate::expression::split_path;
use crate::run::Context;
use crate::size::Tally;
use crate::Error;
use dtl_values::{Coercer, Kind, Object, Value};
use std::sync::Arc;

pub fn helpers() -> Vec<Helper> {
    vec![
        Helper::new(&["keys"])
            .on(Kind::Object, |_, args| {
                Ok(Value::Array(fields(&args[0]).keys().map(Value::Text).collect()))
            })
            .on_each(&[Kind::Array, Kind::Bytes], |_, args| {
                let length = Coercer::default().array(&args[0]).len() as i64;
                Ok(Value::Array((0..length).map(Value::from).collect()))
            })
            .on_any(|_, _| Ok(Value::from(vec![]))),
        Helper::new(&["values"])
            .on(Kind::Array, |_, args| Ok(args[0].clone()))
            .on(Kind::Object, |_, args| {
                Ok(Value::Array(fields(&args[0]).iter().map(|(_, value)| value).collect()))
            }),
        Helper::new(&["pairs"]).on(Kind::Object, |_, args| {
            let mut pairs: Vec<_> = fields(&args[0]).iter().collect();
            pairs.sort_by(|(a, _), (b, _)| a.cmp(b));
            let pair = |(key, value)| Value::from(vec![Value::Text(key), value]);
            Ok(Value::Array(pairs.into_iter().map(pair).collect()))
        }),
        Helper::new(&["flatten"]).on(Kind::Array, flatten_list).on(Kind::Object, flatten_object),
        Helper::new(&["unflatten"]).on(Kind::Object, unflatten),
        Helper::new(&["inject"]).on_each(&[Kind::Object, Kind::Array], inject),
    ]
}

/// The fields of a value that is known to be an object.
fn fields(value: &Value) -> Object {
    if let Value::Object(fields) = value {
        fields.clone()
    } else {
        Object::default()
    }
}

fn flatten_list(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let depth = context.whole(&arg(args, 1))?.unwrap_or(i64::MAX);
    let mut flat = Vec::new();
    add_items(&args[0], depth, &mut flat);
    Ok(flat.into())
}

/// Adds the items of `list`, and of the lists in it down to `depth`.
fn add_items(list: &Value, depth: i64, flat: &mut Vec<Value>) {
    for item in Coercer::default().array(list).iter() {
        if depth > 0 && matches!(item, Value::Array(_)) {
            add_items(&item, depth - 1, flat);
        } else {
            flat.push(item);
        }
    }
}

fn flatten_object(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let separator = match optional(args, 1) {
        Some(separator) => context.text(separator)?.unwrap_or_default(),
        None => ".".into(),
    };
    let prefix = context.text(&arg(args, 2))?;
    let mut flat = Vec::new();
    let tally = &mut context.run.tally_items();
    add_fields(&args[0], prefix.as_deref(), &separator, &mut flat, tally)?;
    Ok(Value::Object(flat.into_iter().collect()))
}

/// Adds every value inside `value`, named by the path that leads to it.
fn add_fields(
    value: &Value,
    path: Option<&str>,
    separator: &str,
    flat: &mut Vec<(Arc<str>, Value)>,
    tally: &mut Tally,
) -> Result<(), Error> {
    let mut inside = |key: &str, value: &Value| match path {
        Some(path) => {
            add_fields(value, Some(&[path, separator, key].concat()), separator, flat, tally)
        }
        None => add_fields(value, Some(key), separator, flat, tally),
    };
    match value {
        Value::Object(fields) => {
            fields.iter().try_for_each(|(key, value)| inside(&key, &value))?;
        }
        Value::Array(items) => {
            items.iter().enumerate().try_for_each(|(at, item)| inside(&at.to_string(), &item))?;
        }
        leaf => {
            let path = path.unwrap_or("");
            tally.add(path.len().saturating_add(leaf.size()))?;
            flat.push((path.into(), leaf.clone()));
        }
    }
    Ok(())
}

fn unflatten(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let separator = match optional(args, 1) {
        Some(separator) => context.search(separator)?,
        None => Some(Search::Text(".".into())),
    };
    let Some(separator) = separator else { return Ok(Value::Undefined) };
    let mut tree = Tree::object();
    let mut tally = context.run.tally_items();
    for (path, value) in fields(&args[0]).iter() {
        let keys: Vec<String> = separator
            .split(context, &path)?
            .iter()
            .filter_map(|key| match key {
                Value::Text(key) => Some(key.to_string()),
                _ => None,
            })
            .collect();
        tree.set(&keys, value, false, &mut tally)?;
    }
    Ok(tree.into_value())
}

fn inject(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let mut tree = Tree::from(args[0].clone());
    let mut tally = context.run.tally_items();
    for (path, value) in fields(&arg(args, 1)).iter() {
        let keys: Vec<String> = split_path(&path).collect();
        tree.set(&keys, value, true, &mut tally)?;
    }
    Ok(tree.into_value())
}
