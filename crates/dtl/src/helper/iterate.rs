//! Helpers that run a transform on each item of a list or object.
//!
//! The helpers come first. Below them is what they share: going through the items, and
//! running one transform many times.

use super::args::{arg, optional};
use super::Helper;
use crate::desk::Parsed;
use crate::run::{Context, Internal, Scope};
use crate::Error;
use dtl_syntax::Uses;
use dtl_values::{default_order, Array, Kind, Object, Value};
use std::cell::{Cell, OnceCell};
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
    let extra = extra(args, 2);
    let (mut changed, mut tally) = (Vec::new(), context.run.tally_items());
    let work = |context: &Context, change: &[ItemTransform], entry: Entry| {
        change[0].run(context, &entry, extra.clone())
    };
    for_each_item(context, &args[0], &[arg(args, 1)], work, |value| {
        tally.add(value.size())?;
        changed.push(value);
        Ok(())
    })?;
    Ok(changed.into())
}

fn grep(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let extra = extra(args, 3);
    let (mut kept, mut tally) = (Vec::new(), context.run.tally_items());
    let transforms: Vec<Value> =
        [Some(test_or_default(args)), optional(args, 2).cloned()].into_iter().flatten().collect();
    let work = |context: &Context, transforms: &[ItemTransform], entry: Entry| {
        if !transforms[0].run(context, &entry, extra.clone())?.is_true() {
            return Ok(None);
        }
        let value = match transforms.get(1) {
            Some(change) => change.run(context, &entry, extra.clone())?,
            None => entry.1,
        };
        Ok(Some((entry.0, value)))
    };
    for_each_item(context, &args[0], &transforms, work, |found| {
        if let Some((key, value)) = found {
            tally.add(value.size())?;
            kept.push((key, value));
        }
        Ok(())
    })?;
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
    let test = ItemTransform::new(&args[0], test_or_default(args));
    let extra = extra(args, 2);
    let items = Items::of(&args[0]);
    for entry in items.iter() {
        if test.run(context, &entry, extra.clone())?.is_true() {
            return Ok(entry.1);
        }
    }
    Ok(Value::Undefined)
}

fn group(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let mut groups = indexmap::IndexMap::<Arc<str>, Vec<Value>>::new();
    let mut tally = context.run.tally_items();
    let transforms: Vec<Value> =
        [Some(arg(args, 1)), optional(args, 2).cloned()].into_iter().flatten().collect();
    let work = |context: &Context, transforms: &[ItemTransform], entry: Entry| {
        let name = transforms[0].run(context, &entry, None)?;
        let Some(name) = context.text(&name)? else { return Ok(None) };
        let value = match transforms.get(1) {
            Some(change) => change.run(context, &entry, None)?,
            None => entry.1,
        };
        Ok(Some((name, value)))
    };
    for_each_item(context, &args[0], &transforms, work, |named| {
        if let Some((name, value)) = named {
            tally.add(value.size().saturating_add(name.len()))?;
            groups.entry(name).or_default().push(value);
        }
        Ok(())
    })?;
    Ok(Value::Object(groups.into_iter().map(|(name, items)| (name, items.into())).collect()))
}

/// Each step needs the result of the one before it, so threads cannot help.
fn reduce(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let items = match &args[0] {
        // Unlike the others, this keeps the order of the fields.
        Value::Object(fields) => Items::Fields(fields, fields.keys().collect()),
        list => Items::of(list),
    };
    let step = ItemTransform::new(&args[0], arg(args, 1));
    let memo_name: Arc<str> = "memo".into();
    let result = items.iter().try_fold(arg(args, 2), |memo, entry| {
        step.run(context, &entry, Some((memo_name.clone(), memo)))
    });
    result
}

fn sort(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let Value::Array(items) = &args[0] else { return Ok(Value::Undefined) };
    let items: Vec<Value> = items.iter().collect();
    let sorted = match optional(args, 1) {
        None => merge_sort(items, &mut |a, b| Ok(default_order(a, b)))?,
        Some(comparison) => {
            let comparison = Repeated::new(comparison.clone());
            let (a_name, b_name): (Arc<str>, Arc<str>) = ("a".into(), "b".into());
            merge_sort(items, &mut |a, b| {
                let pair = [(a_name.clone(), a.clone()), (b_name.clone(), b.clone())];
                let input = Value::Object(pair.into_iter().collect());
                // Anything but a number leaves the two in the order they were in.
                Ok(match comparison.run(context, input, Internal::new())? {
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
    let (mut keyed, mut tally) = (Vec::new(), context.run.tally_items());
    let find_key = |context: &Context, transforms: &[ItemTransform], (_, item): Entry| {
        let key = transforms[0].transform.run(context, item.clone(), Internal::new())?;
        Ok((key, item))
    };
    for_each_item(context, &args[0], &[arg(args, 1)], find_key, |(key, item)| {
        tally.add(key.size())?;
        keyed.push((key, item));
        Ok(())
    })?;
    keyed.sort_by(|(a, _), (b, _)| default_order(a, b));
    debug_assert_eq!(keyed.len(), items.len());
    Ok(Value::Array(keyed.into_iter().map(|(_, item)| item).collect()))
}

fn repeat(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let count = context.whole(&args[0])?.unwrap_or(0);
    let mut current = arg(args, 1);
    let step = Repeated::new(arg(args, 2));
    let stop = optional(args, 3).map(|stop| Repeated::new(stop.clone()));
    for iteration in 0..count {
        let internal = vec![("iteration", Value::from(iteration))];
        current = step.run(context, current, internal.clone())?;
        if let Some(stop) = &stop {
            if stop.run(context, current.clone(), internal)?.is_true() {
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

/// The items of a list, or the fields of an object. Each is read only when it is reached.
enum Items<'c> {
    List(&'c Array),
    Fields(&'c Object, Vec<Arc<str>>),
    None,
}

impl<'c> Items<'c> {
    /// Objects are visited in the order of their keys.
    fn of(collection: &'c Value) -> Self {
        match collection {
            Value::Array(items) => Items::List(items),
            Value::Object(fields) => {
                let mut keys: Vec<_> = fields.keys().collect();
                keys.sort();
                Items::Fields(fields, keys)
            }
            _ => Items::None,
        }
    }

    fn len(&self) -> usize {
        match self {
            Items::List(items) => items.len(),
            Items::Fields(_, keys) => keys.len(),
            Items::None => 0,
        }
    }

    /// The entry at a position below `len()`.
    fn get(&self, at: usize) -> Entry {
        match self {
            Items::List(items) => (Value::from(at as i64), items.get(at).unwrap_or_default()),
            Items::Fields(fields, keys) => {
                let value = fields.get(&keys[at]).unwrap_or_default();
                (Value::Text(keys[at].clone()), value)
            }
            Items::None => Entry::default(),
        }
    }

    fn iter(&self) -> impl Iterator<Item = Entry> + '_ {
        (0..self.len()).map(|at| self.get(at))
    }
}

/// Runs `work` on each item, and gives what it makes to `receive`, in order. Long lists are
/// divided over several threads if the host allows it, and each thread has the transforms
/// ready for itself.
fn for_each_item<Made: Send>(
    context: &Context,
    collection: &Value,
    transforms: &[Value],
    work: impl Fn(&Context, &[ItemTransform], Entry) -> Result<Made, Error> + Sync,
    receive: impl FnMut(Made) -> Result<(), Error>,
) -> Result<(), Error> {
    let items = Items::of(collection);
    let prepare = || {
        let prepared = |transform: &Value| ItemTransform::new(collection, transform.clone());
        transforms.iter().map(prepared).collect::<Vec<_>>()
    };
    let work_at = |context: &Context, prepared: &Vec<ItemTransform>, at| {
        work(context, prepared, items.get(at))
    };
    context.for_each(items.len(), prepare, work_at, receive)
}

/// A transform for the items of one collection. It sees `$item`, `@index` and `@all`. The
/// old names `$index` and `$all` still work.
struct ItemTransform<'c> {
    transform: Repeated,
    all: &'c Value,
    has_warned: Cell<bool>,
    /// These are the same for every item, so they are made once and shared.
    index_name: Arc<str>,
    all_name: Arc<str>,
    item_name: Arc<str>,
}

impl<'c> ItemTransform<'c> {
    fn new(all: &'c Value, transform: Value) -> Self {
        ItemTransform {
            transform: Repeated::new(transform),
            all,
            has_warned: Cell::new(false),
            index_name: "index".into(),
            all_name: "all".into(),
            item_name: "item".into(),
        }
    }

    /// `more` adds a value such as `$extra`.
    ///
    /// Only what the transform uses is there. That saves time, and `all` most of all: every
    /// item would count as a user of the whole list, and threads would wait for each other
    /// to change that count.
    fn run(
        &self,
        context: &Context,
        entry: &Entry,
        more: Option<(Arc<str>, Value)>,
    ) -> Result<Value, Error> {
        let uses = self.transform.ready(context)?.uses;
        if uses.advice().is_some() && !self.has_warned.replace(true) {
            self.transform.warn_about_old_names(context);
        }
        let (index, item) = entry;
        let mut input = Vec::with_capacity(4);
        if uses.old_index || uses.whole_input {
            input.push((self.index_name.clone(), index.clone()));
        }
        if uses.old_all || uses.whole_input {
            input.push((self.all_name.clone(), self.all.clone()));
        }
        input.push((self.item_name.clone(), item.clone()));
        input.extend(more);
        let mut internal = Internal::new();
        if uses.index {
            internal.push(("index", index.clone()));
        }
        if uses.all {
            internal.push(("all", self.all.clone()));
        }
        self.transform.run(context, Value::Object(input.into_iter().collect()), internal)
    }
}

// ---- Running one transform many times ----

/// A transform that a helper runs again and again. It does what
/// [`Context::transform`] does, but finds the transform only once.
struct Repeated {
    transform: Value,
    /// This is made when it is first needed, because a mistake in the transform does not
    /// matter if there are no items.
    ready: OnceCell<Ready>,
}

/// A transform that has been found.
struct Ready {
    body: Body,
    /// The transforms that it can use by name.
    transforms: Value,
    uses: Uses,
}

enum Body {
    Expression(Arc<Parsed>),
    /// Anything else, such as an object that has expressions in it.
    Template(Value),
}

impl Repeated {
    fn new(transform: Value) -> Self {
        Repeated { transform, ready: OnceCell::new() }
    }

    fn run(&self, context: &Context, input: Value, internal: Internal) -> Result<Value, Error> {
        let run = context.run;
        let ready = self.ready(context)?;
        let scope = Scope { input, internal, transforms: ready.transforms.clone() };
        run.nested(|| match &ready.body {
            Body::Expression(expression) => {
                Context { run, scope: &scope, given: 0 }.evaluate(&expression.tree)
            }
            Body::Template(template) => run.fill(&scope, template),
        })
    }

    fn ready(&self, context: &Context) -> Result<&Ready, Error> {
        if let Some(ready) = self.ready.get() {
            return Ok(ready);
        }
        let found = self.find(context)?;
        Ok(self.ready.get_or_init(|| found))
    }

    /// The transform can be an expression, the name of a transform, or the transform itself.
    fn find(&self, context: &Context) -> Result<Ready, Error> {
        let run = context.run;
        let (transforms, name) = match &self.transform {
            Value::Text(name) => (context.scope.transforms.clone(), Some(&**name)),
            other => (other.clone(), None),
        };
        let found = run.find(&transforms, name)?;
        if let Value::Text(text) = &found {
            if let Some(source) = dtl_syntax::extract(text) {
                let expression = run.desk.parse(source)?;
                let uses = expression.uses;
                return Ok(Ready { body: Body::Expression(expression), transforms, uses });
            }
        }
        let mut uses = Uses::default();
        for_each_expression(context, &found, &mut |_, expression| uses = uses.and(expression.uses));
        Ok(Ready { body: Body::Template(found), transforms, uses })
    }

    /// Tells the host about every expression that uses `$index` or `$all`.
    fn warn_about_old_names(&self, context: &Context) {
        let transforms = &context.scope.transforms;
        let name = if let Value::Text(name) = &self.transform { Some(&**name) } else { None };
        let start = if name.is_some() { transforms } else { &self.transform };
        let Ok(found) = context.run.find(start, name) else { return };
        for_each_expression(context, &found, &mut |text, expression| {
            if let Some(advice) = expression.uses.advice() {
                context.run.warn(&format!("{advice}: {text}"));
            }
        });
    }
}

/// Visits the expressions in a template. One that cannot be parsed is left out, because
/// that is an error when it runs.
fn for_each_expression(context: &Context, template: &Value, visit: &mut dyn FnMut(&str, &Parsed)) {
    match template {
        Value::Text(text) => {
            let Some(source) = dtl_syntax::extract(text) else { return };
            if let Ok(expression) = context.run.desk.parse(source) {
                visit(text, &expression);
            }
        }
        Value::Array(items) => {
            items.iter().for_each(|item| for_each_expression(context, &item, visit));
        }
        Value::Object(fields) => {
            fields.iter().for_each(|(_, field)| for_each_expression(context, &field, visit));
        }
        _ => {}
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
