//! `apply()`: which transform runs, what stops it, and what hosts can add.

mod support;

use dtl::values::{from_json, to_json, Kind};
use dtl::{Engine, Error, Helper, Options, Settings, Value};
use serde_json::{json, Value as Json};
use std::sync::{Arc, Mutex};
use support::show;

fn apply(transforms: Json, name: Option<&str>) -> Json {
    let input = from_json(json!({"a": 1, "b": 2}));
    let result = Engine::new().apply(&input, &from_json(transforms), name, &Options::default());
    show(&result.unwrap())
}

fn failure(source: &str, options: &Options) -> Error {
    let transform = Value::text(format!("(: {source} :)"));
    Engine::new().apply(&from_json(json!({"a": 1})), &transform, None, options).unwrap_err()
}

#[test]
fn chooses_the_transform_to_run() {
    let named = json!({"out": "(: $a -> 'other' :)", "other": {"n": "(: $. :)", "plain": "text"}});
    assert_eq!(apply(json!("(: $a :)"), None), json!(1));
    assert_eq!(apply(json!({"x": "(: $a :)", "y": ["(: $b :)"]}), None), json!({"x": 1, "y": [2]}));
    assert_eq!(apply(json!({"out": {"out": "(: $a :)", "z": 0}}), None), json!({"out": 1, "z": 0}));
    assert_eq!(apply(named.clone(), None), json!({"n": 1, "plain": "text"}));
    assert_eq!(
        apply(named.clone(), Some("other")),
        json!({"n": {"a": 1, "b": 2}, "plain": "text"})
    );
    assert_eq!(apply(named.clone(), Some("other.plain")), json!("text"));
    assert_eq!(apply(named, Some("(: $b -> 'other' :)")), json!({"n": 2, "plain": "text"}));
}

#[test]
fn only_these_things_stop_a_transform() {
    let options = Options::default();
    assert!(matches!(failure("1 +", &options), Error::Parse { .. }));
    assert!(matches!(failure("$a -> '(: 1 + :)'", &options), Error::Parse { .. }));
    assert_eq!(failure("nope(1)", &options), Error::UnknownHelper("nope".into()));
    assert!(matches!(failure("'a' =~ /(/", &options), Error::Regex { .. }));
    assert!(matches!(failure("1..1e12", &options), Error::RangeTooLong { .. }));
}

#[test]
fn tetchy_mode_stops_on_unusable_values_and_missing_paths() {
    let tetchy = Options::from(Settings { tetchy: true, ..Settings::default() });
    assert!(matches!(failure("$a + 'x'", &tetchy), Error::Unusable(_)));
    assert!(matches!(failure("'x' & [1]", &tetchy), Error::Unusable(_)));
    let error = failure("$x.y.z", &tetchy);
    assert_eq!(error.to_string(), "nothing to read from at $x");
    let fine = Value::text("(: [$a + '2' ($a + $missing) num('x') $missing] :)");
    let input = from_json(json!({"a": 1}));
    let result = Engine::new().apply(&input, &fine, None, &tetchy).unwrap();
    assert_eq!(show(&result), json!([3, 1, null, null]));
}

#[test]
fn hosts_can_add_helpers_at_any_time() {
    let mut engine = Engine::new();
    let transform = json!("(: shout($name) & shout(5) & shout($missing) :)");
    assert_eq!(engine.validate(&transform).warnings.len(), 1);
    engine.register(Helper::new(&["shout"]).on(Kind::Text, |_, args| {
        let Value::Text(text) = &args[0] else { unreachable!("the engine coerces it") };
        Ok(Value::text(format!("{}!", text.to_uppercase())))
    }));
    assert!(engine.validate(&transform).warnings.is_empty());
    let input = from_json(json!({"name": "jo"}));
    let result = engine.apply(&input, &from_json(transform), None, &Options::default());
    assert_eq!(show(&result.unwrap()), json!("JO!5!"));
}

#[test]
fn one_engine_serves_many_threads() {
    let engine = Engine::new();
    std::thread::scope(|scope| {
        for n in 0..8 {
            let engine = &engine;
            scope.spawn(move || {
                let transform = Value::text("(: $. * 2 & '' =~ /^\\d+$/ :)");
                for _ in 0..200 {
                    let result =
                        engine.apply(&Value::from(n), &transform, None, &Options::default());
                    assert!(result.unwrap().is_true());
                }
            });
        }
    });
}

#[test]
fn runaway_recursion_stops_on_a_small_stack() {
    let run = || {
        let nested = format!("{}$. -> 'out'{}", "(".repeat(90), ")".repeat(90));
        let transform = from_json(json!({"out": format!("(: {nested} :)")}));
        Engine::new().apply(&Value::from(1), &transform, None, &Options::default()).unwrap_err()
    };
    let thread = std::thread::Builder::new().stack_size(2 << 20).spawn(run).unwrap();
    assert_eq!(thread.join().unwrap(), Error::TooDeep { limit: 50 });
}

#[test]
fn debug_output_goes_to_the_host() {
    let seen = Mutex::new(Vec::new());
    let mut engine = Engine::new();
    engine.register(Helper::new(&["peek"]).on_any(|context, args| {
        context.debug("peek", &args[0]);
        Ok(args[0].clone())
    }));
    let debug =
        |label: &str, value: &Value| seen.lock().unwrap().push((label.to_string(), show(value)));
    let options = Options { debug: &debug, ..Options::default() };
    engine.apply(&Value::from(4), &Value::text("(: peek($.) :)"), None, &options).unwrap();
    assert_eq!(seen.into_inner().unwrap(), [("peek".to_string(), json!(4))]);
}

#[test]
fn a_host_can_have_its_own_time_zones() {
    let mut engine = Engine::new();
    engine.set_zone_lookup(Arc::new(|name, time| match name {
        "Mars/Base" if time >= 0 => Some(90),
        "Mars/Base" => Some(-90),
        _ => None,
    }));
    engine.set_timezone("Mars/Base").unwrap();
    assert!(engine.set_timezone("America/Denver").is_err());
    let look = |source: &str| {
        let transform = Value::text(format!("(: {source} :)"));
        let result =
            engine.apply(&Value::Undefined, &transform, None, &Options::default()).unwrap();
        to_json(&result).unwrap()
    };
    assert_eq!(look("strftime('%H:%M' 0)"), json!("01:30"));
    assert_eq!(look("tz_offset('Mars/Base' (0 - 1))"), json!(-90));
    assert_eq!(look("tz_offset('UTC')"), json!(0));
}
