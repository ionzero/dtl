//! DTL always runs: a helper given values that make no sense gives some value,
//! usually `undefined`. It never fails, and never stops the process.

mod support;

use dtl::values::{Number, Regex};
use dtl::{Engine, Options, Value};
use std::sync::Arc;

/// Values chosen to be awkward: missing, empty, huge, tiny, negative and of
/// every type.
fn awkward_values() -> Vec<(&'static str, Value)> {
    let number = |text| Value::Number(Number::parse(text).unwrap());
    let object = |fields: &[(&str, i64)]| {
        Value::Object(fields.iter().map(|(k, v)| ((*k).into(), Value::from(*v))).collect())
    };
    let regex = Regex { pattern: "a|(b)".into(), flags: "g".into() };
    vec![
        ("nothing", Value::Undefined),
        ("null", Value::Null),
        ("yes", Value::from(true)),
        ("zero", Value::from(0)),
        ("seven", Value::from(7)),
        ("minus", number("-2.5")),
        ("huge", number("9e999")),
        ("tiny", number("-1e-999")),
        ("big", number("99999999999999999999")),
        ("blank", Value::text("")),
        ("word", Value::text("añ😀 %s {$x} \\")),
        ("digits", Value::text("12")),
        ("none", Value::from(vec![])),
        ("list", Value::from(vec![Value::from(2), Value::text("b"), Value::Null])),
        ("nested", Value::from(vec![Value::from(vec![Value::from(1)]), object(&[("k", 1)])])),
        ("empty", object(&[])),
        ("fields", object(&[("a", 1), ("+", 2), ("x.9.y", 3)])),
        ("bytes", Value::bytes([0, 255, 104])),
        ("regex", Value::Regex(Arc::new(regex))),
        ("code", Value::text("(: $item & 1 :)")),
    ]
}

#[test]
fn every_helper_copes_with_every_kind_of_value() {
    let engine = Engine::new();
    let values = awkward_values();
    let input = Value::Object(values.iter().map(|(k, v)| ((*k).into(), v.clone())).collect());
    let names: Vec<String> = values.iter().map(|(name, _)| format!("${name}")).collect();
    let mut calls = 0;
    let mut problems = Vec::new();
    let mut run = |source: String| {
        calls += 1;
        let transform = Value::text(format!("(: {source} :)"));
        if let Err(error) = engine.apply(&input, &transform, None, &Options::default()) {
            problems.push(format!("{source}: {error}"));
        }
    };
    for helper in engine.helper_names() {
        // Real work by design, and tested elsewhere.
        if helper == "scrypt" {
            continue;
        }
        run(format!("{helper}()"));
        for first in &names {
            run(format!("{helper}({first})"));
            for second in &names {
                run(format!("{helper}({first} {second})"));
                run(format!("{helper}({first} $code {second})"));
                run(format!("{helper}({first} {second} $minus $word)"));
                run(format!("{helper}($seven {first} {second})"));
            }
        }
    }
    println!("{calls} calls");
    assert!(
        problems.is_empty(),
        "{} failed:\n{}",
        problems.len(),
        problems[..problems.len().min(40)].join("\n")
    );
}

#[test]
fn data_cannot_be_nested_deeply_enough_to_exhaust_the_stack() {
    let run = || {
        let transform = Value::text("(: reduce(1..100000 '(: [$memo] :)') :)");
        Engine::new().apply(&Value::Undefined, &transform, None, &Options::default()).unwrap_err()
    };
    let thread = std::thread::Builder::new().stack_size(2 << 20).spawn(run).unwrap();
    assert_eq!(thread.join().unwrap().to_string(), "nested more than 500 levels deep");
}
