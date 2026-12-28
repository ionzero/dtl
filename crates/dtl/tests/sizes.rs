//! Limits on the size of values, which keep a bad transform from using up
//! memory.

mod support;

use dtl::values::from_json;
use dtl::{Engine, Error, Options, Settings, Value};
use serde_json::{json, Value as Json};
use support::show;

fn run(source: &str, input: &Value, settings: Settings) -> Result<Json, Error> {
    let transform = Value::text(format!("(: {source} :)"));
    let options = Options::from(settings);
    Engine::new().apply(input, &transform, None, &options).map(|value| show(&value))
}

fn small() -> Settings {
    let (value, total) = (Some(10_000), Some(100_000));
    Settings { max_value_size: value, max_total_size: total, ..Settings::default() }
}

/// Every way found to make a lot from a little.
const RUNAWAYS: [(&str, &str); 24] = [
    ("max_value_size", "repeat(60 'aaaaaaaa' '(: $. & $. :)')"),
    ("max_value_size", "length(repeat(60 'aaaaaaaa' '(: $. & $. :)'))"),
    ("max_value_size", "repeat(60 'aaaaaaaa' '(: &($. $.) :)')"),
    ("max_value_size", "repeat(60 to_bytes('aaaaaaaa') '(: $. & $. :)')"),
    ("max_value_size", "repeat(60 'ab' '(: replace($. /./g $.) :)')"),
    ("max_value_size", "repeat(60 'ab' '(: sprintf(\"%1$s%1$s\" $.) :)')"),
    ("max_value_size", "repeat(60 'ab' '(: template($. \"{$.}{$.}\") :)')"),
    ("max_value_size", "repeat(60 'ab' '(: join([$. $.] $.) :)')"),
    ("max_value_size", "repeat(60 '\"' '(: to_json($.) :)')"),
    ("max_value_size", "repeat(60 'ab' '(: to_base64($.) :)')"),
    ("max_value_size", "repeat(60 'a.' '(: escape($. \"[a.]\") & $. :)')"),
    ("max_value_size", "join(1..9000 'abcdefgh')"),
    ("max_total_size", "map(1..1000 '(: sprintf(\"%1000d\" $item) :)')"),
    ("max_total_size", "length(map(1..1000 '(: sprintf(\"%1000d\" $item) :)'))"),
    ("max_total_size", "length(grep(1..1000 '(: 1 :)' '(: sprintf(\"%1000d\" $item) :)'))"),
    ("max_total_size", "group(1..1000 '(: 1 :)' '(: sprintf(\"%1000d\" $item) :)')"),
    ("max_total_size", "sort_by(1..1000 '(: sprintf(\"%1000d\" $.) :)')"),
    ("max_total_size", "repeat(40 [1] '(: [$. $.] :)')"),
    ("max_total_size", "repeat(40 [1] '(: $. & $. :)')"),
    ("max_total_size", "repeat(40 1 '(: {(\"a\" $.) (\"b\" $.)} :)')"),
    ("max_total_size", "explode(sprintf('%9000d' 1))"),
    ("max_total_size", "bit_group(sprintf('%9000d' 1) 1)"),
    ("max_total_size", "unflatten({('a.9999' 1) ('b.9999' 1)})"),
    ("max_total_size", "length(flatten({('k' 1..100)} sprintf('%9000d' 1)))"),
];

#[test]
fn runaway_growth_stops() {
    for (expected, source) in RUNAWAYS {
        match run(source, &Value::Undefined, small()) {
            Err(Error::TooLarge { setting, .. }) => assert_eq!(setting, expected, "{source}"),
            other => panic!("{source}: {:?}", other.map(|json| json.to_string().len())),
        }
    }
}

#[test]
fn the_default_limits_stop_doubling_too() {
    let source = "repeat(60 'aaaaaaaa' '(: $. & $. :)')";
    let error = run(source, &Value::Undefined, Settings::default()).unwrap_err();
    let message = "data is larger than 50000000 bytes, the limit set by max_value_size";
    assert_eq!(error.to_string(), message);
}

#[test]
fn work_on_a_large_input_may_be_as_large_as_the_input() {
    let long = "x".repeat(50_000);
    let rows: Vec<Json> = (0..5_000).map(|n| json!({"id": n, "name": "someone"})).collect();
    let input = from_json(json!({"long": long, "rows": rows}));
    assert_eq!(run("length($long)", &input, small()), Ok(json!(50_000)));
    assert_eq!(run("length(lc($long))", &input, small()), Ok(json!(50_000)));
    assert_eq!(run("length(grep($rows '(: $item.id >= 0 :)'))", &input, small()), Ok(json!(5_000)));
    // The result itself gets no extra room.
    assert!(matches!(run("$rows", &input, small()), Err(Error::TooLarge { .. })));
}

#[test]
fn limits_can_be_set_on_the_engine_and_for_one_run() {
    let transform = Value::text("(: sprintf('%100d' 1) :)");
    let limited = Settings { max_value_size: Some(50), ..Settings::default() };
    let mut engine = Engine::new();
    engine.settings = limited;
    let run = |options: &Options| engine.apply(&Value::Undefined, &transform, None, options);
    assert!(run(&Options::default()).is_err());
    assert!(run(&Options::from(Settings { max_value_size: None, ..limited })).is_ok());
    assert!(run(&Options::from(Settings { max_value_size: Some(100), ..limited })).is_ok());
}
