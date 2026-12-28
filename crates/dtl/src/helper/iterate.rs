//! Helpers that run a transform on each item of a list or object.
//!
//! The helpers come first. Below them is what they share: going through the items, and
//! running one transform many times.

use super::args::{arg, optional};
use super::Helper;
use crate::run::{Context, Internal, Scope};
use crate::Error;
use dtl_syntax::Expr;
use dtl_values::{default_order, Array, Kind, Object, Value};
use std::cell::OnceCell;
use std::cmp::Ordering;
use std::sync::Arc;

const COLLECTIONS: [Kind; 2] = [Kind::Array, Kind::Object];

/// What `grep()` and `first()` look for when not told.
const NOT_EMPTY: &str = "(: !empty($item) :)";

pub fn helpers() -> Vec<Helper> {
    vec![
        Helper::new(&["map"]).on_each(&COLLECTIONS, map),
        Helper::new(&["grep"]).on_each(&COLLECTIONS, grep),
        Helper::new(&["first"]).on(Kind::Array, first),
        Helper::new(&["group"]).on_each(&COLLECTIONS, group),
        Helper::new(&["reduce"]).on_each(&COLLECTIONS, reduce),
        Helper::new(&["sort"]).on(Kind::Array, sort),
        Helper::new(&["sort_by"]).on(Kind::Array, sort_by),
        Helper::new(&["repeat"]).on(Kind::Number, repeat),
        Helper::new(&["chain"]).on_any(chain),
        Helper::new(&["derive"]).on_any(derive),
    ]
}

fn extra(args: &[Value], index: usize) -> Option<(Arc<str>, Value)> {
    optional(args, index).map(|value| ("extra".into(), value.clone()))
}

fn test_or_default(args: &[Value]) -> Value {
    optional(args, 1).cloned().unwrap_or_else(|| Value::text(NOT_EMPTY))
}

fn map(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let change = ItemTransform::new(context, &args[0], arg(args, 1));
    let extra = extra(args, 2);
    let changed = entries(&args[0]).map(|entry| change.run(&entry, extra.clone()));
    Ok(context.collect(changed)?.into())
}

fn grep(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let test = ItemTransform::new(context, &args[0], test_or_default(args));
    let change = optional(args, 2);
    let change = change.map(|change| ItemTransform::new(context, &args[0], change.clone()));
    let extra = extra(args, 3);
    let (mut kept, mut tally) = (Vec::new(), context.run.tally_items());
    for entry in entries(&args[0]) {
        if test.run(&entry, extra.clone())?.is_true() {
            let value = match &change {
                Some(change) => change.run(&entry, extra.clone())?,
                None => entry.1.clone(),
            };
            tally.add(value.size())?;
            kept.push((entry.0, value));
        }
    }
    Ok(match args[0] {
        Value::Object(_) => {
            let field =
                |(key, value)| if let Value::Text(key) = key { Some((key, value)) } else { None };
            Value::Object(kept.into_iter().filter_map(field).collect())
        }
        _ => Value::Array(kept.into_iter().map(|(_, value)| value).collect()),
    })
}

fn first(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let test = ItemTransform::new(context, &args[0], test_or_default(args));
    let extra = extra(args, 2);
    for entry in entries(&args[0]) {
        if test.run(&entry, extra.clone())?.is_true() {
            return Ok(entry.1);
        }
    }
    Ok(Value::Undefined)
}

fn group(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let mut groups = indexmap::IndexMap::<Arc<str>, Vec<Value>>::new();
    let mut tally = context.run.tally_items();
    let find_name = ItemTransform::new(context, &args[0], arg(args, 1));
    let change = optional(args, 2);
    let change = change.map(|change| ItemTransform::new(context, &args[0], change.clone()));
    for entry in entries(&args[0]) {
        let name = find_name.run(&entry, None)?;
        let Some(name) = context.text(&name)? else { continue };
        let value = match &change {
            Some(change) => change.run(&entry, None)?,
            None => entry.1,
        };
        tally.add(value.size().saturating_add(name.len()))?;
        groups.entry(name).or_default().push(value);
    }
    Ok(Value::Object(groups.into_iter().map(|(name, items)| (name, items.into())).collect()))
}

fn reduce(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let mut entries: Box<dyn Iterator<Item = _>> = match &args[0] {
        Value::Object(fields) => Box::new(fields.iter().map(|(k, v)| (Value::Text(k), v))),
        list => entries(list),
    };
    let step = ItemTransform::new(context, &args[0], arg(args, 1));
    let memo_name: Arc<str> = "memo".into();
    entries.try_fold(arg(args, 2), |memo, entry| step.run(&entry, Some((memo_name.clone(), memo))))
}

fn sort(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let Value::Array(items) = &args[0] else { return Ok(Value::Undefined) };
    let items: Vec<Value> = items.iter().collect();
    let sorted = match optional(args, 1) {
        None => merge_sort(items, &mut |a, b| Ok(default_order(a, b)))?,
        Some(comparison) => {
            let comparison = Repeated::new(context, comparison.clone());
            let (a_name, b_name): (Arc<str>, Arc<str>) = ("a".into(), "b".into());
            merge_sort(items, &mut |a, b| {
                let pair = [(a_name.clone(), a.clone()), (b_name.clone(), b.clone())];
                let input = Value::Object(pair.into_iter().collect());
                // Anything but a number leaves the two in the order they were in.
                Ok(match comparison.run(input, Internal::new())? {
                    Value::Number(answer) => answer.cmp(&0.into()),
                    _ => Ordering::Equal,
                })
            })?
        }
    };
    Ok(sorted.into())
}

fn sort_by(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let Value::Array(items) = &args[0] else { return Ok(Value::Undefined) };
    let find_key = Repeated::new(context, arg(args, 1));
    let keys = context.collect(items.iter().map(|item| find_key.run(item, Internal::new())))?;
    let mut items: Vec<(Value, Value)> = keys.into_iter().zip(items.iter()).collect();
    items.sort_by(|(a, _), (b, _)| default_order(a, b));
    Ok(Value::Array(items.into_iter().map(|(_, item)| item).collect()))
}

fn repeat(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let count = context.whole(&args[0])?.unwrap_or(0);
    let mut current = arg(args, 1);
    let step = Repeated::new(context, arg(args, 2));
    let stop = optional(args, 3).map(|stop| Repeated::new(context, stop.clone()));
    for iteration in 0..count {
        let internal = vec![("iteration", Value::from(iteration))];
        current = step.run(current, internal.clone())?;
        if let Some(stop) = &stop {
            if stop.run(current.clone(), internal)?.is_true() {
                break;
            }
        }
    }
    Ok(current)
}

/// A list of steps, given directly or as the name of a transform.
fn steps(context: &Context, steps: Value) -> Option<Array> {
    let steps = if let Value::Text(name) = &steps { context.named(name) } else { steps };
    if let Value::Array(steps) = steps {
        Some(steps)
    } else {
        None
    }
}

fn chain(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let Some(steps) = steps(context, arg(args, 1)) else { return Ok(Value::Undefined) };
    let result =
        steps.iter().try_fold(args[0].clone(), |data, step| context.transform(data, &step));
    result
}

fn derive(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let Some(rules) = steps(context, arg(args, 1)) else { return Ok(Value::Undefined) };
    for rule in rules.iter() {
        let Value::Array(rule) = rule else { continue };
        let run = |at| context.transform(args[0].clone(), &rule.get(at).unwrap_or_default());
        if run(0)?.is_true() {
            return run(1);
        }
    }
    Ok(Value::Undefined)
}

// ---- The items, and what a transform sees of them ----

/// An item, after its position or key.
type Entry = (Value, Value);

/// The items with their positions or keys. Objects are visited in the order of
/// their keys. Each is read only when it is reached.
fn entries(collection: &Value) -> Box<dyn Iterator<Item = Entry> + '_> {
    match collection {
        Value::Array(items) => {
            Box::new(items.iter().enumerate().map(|(at, item)| (Value::from(at as i64), item)))
        }
        Value::Object(fields) => {
            let mut keys: Vec<_> = fields.keys().collect();
            keys.sort();
            Box::new(keys.into_iter().map(|key| {
                let value = fields.get(&key).unwrap_or_default();
                (Value::Text(key), value)
            }))
        }
        _ => Box::new(std::iter::empty()),
    }
}

/// A transform for the items of one collection. It sees `$item`, `$index` and `$all`,
/// and `@index` and `@all`.
struct ItemTransform<'c> {
    transform: Repeated<'c>,
    all: &'c Value,
    /// These are the same for every item, so they are made once and shared.
    index_name: Arc<str>,
    all_name: Arc<str>,
    item_name: Arc<str>,
}

impl<'c> ItemTransform<'c> {
    fn new(context: &'c Context<'c>, all: &'c Value, transform: Value) -> Self {
        ItemTransform {
            transform: Repeated::new(context, transform),
            all,
            index_name: "index".into(),
            all_name: "all".into(),
            item_name: "item".into(),
        }
    }

    /// `more` adds a value such as `$extra`.
    fn run(&self, entry: &Entry, more: Option<(Arc<str>, Value)>) -> Result<Value, Error> {
        let (index, item) = entry;
        let mut input: Object = [
            (self.index_name.clone(), index.clone()),
            (self.all_name.clone(), self.all.clone()),
            (self.item_name.clone(), item.clone()),
        ]
        .into_iter()
        .collect();
        input.extend(more);
        let internal = vec![("index", index.clone()), ("all", self.all.clone())];
        self.transform.run(Value::Object(input), internal)
    }
}

// ---- Running one transform many times ----

/// A transform that a helper runs again and again. It does what
/// [`Context::transform`] does, but finds the expression only once.
struct Repeated<'c> {
    context: &'c Context<'c>,
    transform: Value,
    /// The expression, if the transform is no more than that. It is found when it is
    /// first needed, because a mistake in it does not matter if there are no items.
    expression: OnceCell<Option<Arc<Expr>>>,
}

impl<'c> Repeated<'c> {
    fn new(context: &'c Context<'c>, transform: Value) -> Self {
        Repeated { context, transform, expression: OnceCell::new() }
    }

    fn run(&self, input: Value, internal: Internal) -> Result<Value, Error> {
        let run = self.context.run;
        let transforms = self.context.scope.transforms.clone();
        let scope = Scope { input, internal, transforms };
        match self.expression()? {
            Some(expression) => run.nested(|| {
                let context = Context { run, scope: &scope, given: 0 };
                context.evaluate(expression)
            }),
            None => run.transform(scope, &self.transform, None),
        }
    }

    fn expression(&self) -> Result<Option<&Arc<Expr>>, Error> {
        if self.expression.get().is_none() {
            let found = self.find_expression()?;
            return Ok(self.expression.get_or_init(|| found).as_ref());
        }
        Ok(self.expression.get().and_then(Option::as_ref))
    }

    /// The transform can be the expression itself, or the name of one. Anything else, such
    /// as an object that has expressions in it, gives nothing.
    fn find_expression(&self) -> Result<Option<Arc<Expr>>, Error> {
        let Value::Text(text) = &self.transform else { return Ok(None) };
        let engine = self.context.run.engine;
        if let Some(source) = dtl_syntax::extract(text) {
            return engine.parse(source).map(Some);
        }
        let name = text.strip_prefix('$').unwrap_or(text);
        let Value::Text(named) = self.context.named(name) else { return Ok(None) };
        match dtl_syntax::extract(&named) {
            Some(source) => engine.parse(source).map(Some),
            None => Ok(None),
        }
    }
}

// ---- Sorting ----

/// Sorts, keeping equal items in their original order.
///
/// Unlike the standard sort, the comparison can fail, and one that contradicts
/// itself gives some order instead of a panic. Both matter here, because the
/// comparison is written by the user.
fn merge_sort(
    mut items: Vec<Value>,
    compare: &mut dyn FnMut(&Value, &Value) -> Result<Ordering, Error>,
) -> Result<Vec<Value>, Error> {
    if items.len() < 2 {
        return Ok(items);
    }
    let right = items.split_off(items.len() / 2);
    let mut left = merge_sort(items, compare)?.into_iter().peekable();
    let mut right = merge_sort(right, compare)?.into_iter().peekable();
    let mut sorted = Vec::with_capacity(left.len() + right.len());
    while let (Some(a), Some(b)) = (left.peek(), right.peek()) {
        let from = if compare(a, b)?.is_gt() { &mut right } else { &mut left };
        sorted.extend(from.next());
    }
    sorted.extend(left);
    sorted.extend(right);
    Ok(sorted)
}
