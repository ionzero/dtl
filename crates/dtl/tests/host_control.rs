//! Input that stays with the host.

mod support;

use dtl::values::host::{Host, Reply, Step};
use dtl::values::{from_json, Kind};
use dtl::{Engine, Error, Helper, Options, Settings, Value};
use serde_json::{json, Value as Json};
use std::sync::atomic::Ordering::SeqCst;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use support::host::TestHost;
use support::{decode, show};

fn expression(source: &str) -> Value {
    Value::text(format!("(: {source} :)"))
}

/// A result or an error, in a form that can be compared.
fn outcome(result: Result<Value, Error>) -> Result<String, Error> {
    result.map(|value| {
        assert!(value.is_complete(), "a result must not depend on the host");
        format!("{} {}", value.kind(), show(&value))
    })
}

/// The recorded DTL 6.0 cases: input, transforms, name and settings.
fn recorded() -> Vec<(Value, Value, Option<String>, Settings)> {
    let cases = include_str!("../../../conformance/cases.jsonl").lines().map(|line| {
        let case: Json = serde_json::from_str(line).unwrap();
        let settings = Settings { tetchy: case["tetchy"] == true, ..Settings::default() };
        let name = case["name"].as_str().map(String::from);
        (decode(&case["input"]), decode(&case["transforms"]), name, settings)
    });
    cases.collect()
}

fn fixed(settings: Settings) -> Options<'static> {
    Options {
        settings: Some(settings),
        clock: &|| 1_446_002_614_265,
        random: &|bytes| bytes.fill(7),
        ..Options::default()
    }
}

#[test]
fn results_are_the_same_whichever_way_the_input_is_given() {
    let engine = Engine::new();
    let mut questions = 0;
    for (input, transforms, name, settings) in recorded() {
        let options = fixed(settings);
        let local = outcome(engine.apply(&input, &transforms, name.as_deref(), &options));
        for (whole_below, host_cache_size) in [(usize::MAX, 16_000_000), (usize::MAX, 0), (1, 1000)]
        {
            let host = Arc::new(TestHost { whole_below, ..TestHost::new(&input) });
            let options = fixed(Settings { host_cache_size, ..settings });
            let result = engine.apply_host(host.clone(), &transforms, name.as_deref(), &options);
            assert_eq!(outcome(result), local, "{} {}", show(&transforms), show(&input));
            questions += host.questions.load(SeqCst);
        }
    }
    println!("{questions} questions");
    assert!(questions > 5_000);
}

/// Whatever an expression does with what it reads, a failure must stop it.
#[test]
fn a_failure_to_read_is_never_taken_for_missing_data() {
    let engine = Engine::new();
    let mut failures = 0;
    for (input, transforms, name, settings) in recorded() {
        let run = |fail_at| {
            let host = Arc::new(TestHost { fail_at, ..TestHost::new(&input) });
            let result =
                engine.apply_host(host.clone(), &transforms, name.as_deref(), &fixed(settings));
            (result, host.questions.load(SeqCst))
        };
        let (_, count) = run(0);
        for fail_at in (1..=count).step_by(1 + count / 20) {
            let lost = Error::Host { message: "connection lost".to_string() };
            assert_eq!(run(fail_at).0.unwrap_err(), lost, "{fail_at} {}", show(&transforms));
            failures += 1;
        }
    }
    println!("{failures} failures");
    assert!(failures > 1_500);
}

fn people() -> Value {
    let person = |n| json!({"id": n, "name": format!("p{n}"), "tags": ["a", "b"]});
    from_json(json!({"people": (0..1000).map(person).collect::<Vec<_>>(), "other": "x"}))
}

#[track_caller]
fn asks(source: &str, expected: Json, questions: usize) {
    let host = Arc::new(TestHost::new(&people()));
    let result =
        Engine::new().apply_host(host.clone(), &expression(source), None, &Options::default());
    assert_eq!(show(&result.unwrap()), expected, "{source}");
    assert_eq!(host.questions.load(SeqCst), questions, "{source}");
}

#[test]
fn only_what_is_needed_is_read() {
    asks("1 + 1", json!(2), 1);
    asks("$other", json!("x"), 2);
    asks("length($people)", json!(1000), 2);
    asks("$people[-1].name", json!("p999"), 4);
    // The second time, everything is remembered.
    asks("$people.5.name & $people.5.name & $people.5.name", json!("p5p5p5"), 4);
    asks("$nothing & $nothing", json!("undefined"), 2);
    // The first three people, and one field of each.
    asks("(first($people '(: $item.id == 2 :)')).name", json!("p2"), 9);
    asks("length(grep($people '(: $item.id < 10 :)'))", json!(10), 2002);
    asks("keys($people.0)", json!(["id", "name", "tags"]), 4);
}

#[test]
fn a_small_cache_still_gives_the_right_answer() {
    let source = "reduce(1..3 '(: $memo + length(grep($extra 1)) :)' 0) + length(map($people '(: $item.name :)'))";
    let source = source.replace("grep($extra 1)", "$all");
    for host_cache_size in [0, 500, 100_000] {
        let host = Arc::new(TestHost::new(&people()));
        let options = Options::from(Settings { host_cache_size, ..Settings::default() });
        let result = Engine::new().apply_host(host, &expression(&source), None, &options);
        assert_eq!(show(&result.unwrap()), json!(1009));
    }
}

/// Data that contains itself, as a host's objects can.
struct Endless;

impl Host for Endless {
    fn read(&self, path: &[Step]) -> Result<Reply, String> {
        Ok(if path.len().is_multiple_of(2) {
            Reply::Object
        } else {
            Reply::Array { length: usize::MAX }
        })
    }

    fn keys(&self, _: &[Step]) -> Result<Vec<Arc<str>>, String> {
        Ok(vec!["self".into()])
    }
}

#[test]
fn endless_data_is_an_error_and_not_a_hang() {
    let run = || {
        let options = Options::from(Settings {
            time_limit: Some(Duration::from_millis(200)),
            ..Settings::default()
        });
        for source in [
            "$.",
            "$. == $.",
            "to_json($.)",
            "flatten($.)",
            "$self & 1",
            "sort($self)",
            "map($self '(: 1 :)')",
            "$self.0 -> '(: $. :)'",
        ] {
            let result =
                Engine::new().apply_host(Arc::new(Endless), &expression(source), None, &options);
            let error = result.unwrap_err();
            let is_limit = matches!(
                error,
                Error::TooDeep { .. } | Error::TimeLimit { .. } | Error::TooLarge { .. }
            );
            assert!(is_limit, "{source}: {error}");
        }
    };
    std::thread::Builder::new().stack_size(2 << 20).spawn(run).unwrap().join().unwrap();
}

#[test]
fn the_limits_on_size_make_room_for_what_was_read() {
    let small = Settings {
        max_value_size: Some(1000),
        max_total_size: Some(20_000),
        ..Settings::default()
    };
    let input = from_json(json!({"long": "x".repeat(5000), "rows": vec!["some text"; 5000]}));
    let run = |source: &str| {
        let host = Arc::new(TestHost::new(&input));
        Engine::new().apply_host(host, &expression(source), None, &Options::from(small))
    };
    assert_eq!(show(&run("length(lc($long))").unwrap()), json!(5000));
    assert_eq!(show(&run("length(grep($rows '(: 1 :)'))").unwrap()), json!(5000));
    assert!(matches!(run("$rows"), Err(Error::TooLarge { .. })));
    assert!(matches!(run("$rows & $rows & $rows & $rows & $rows"), Err(Error::TooLarge { .. })));
}

#[test]
fn a_value_that_a_helper_keeps_cannot_reach_the_host_after_the_run() {
    let kept = Arc::new(Mutex::new(Value::Undefined));
    let keeper = kept.clone();
    let mut engine = Engine::new();
    engine.register(Helper::new(&["keep"]).on(Kind::Array, move |_, args| {
        *keeper.lock().unwrap() = args[0].clone();
        Ok(Value::from(1))
    }));
    let host = Arc::new(TestHost::new(&people()));
    engine
        .apply_host(host.clone(), &expression("keep($people)"), None, &Options::default())
        .unwrap();
    let before = host.questions.load(SeqCst);
    let Value::Array(people) = &*kept.lock().unwrap() else { panic!("a list was kept") };
    assert_eq!(people.iter().count(), 0);
    assert!(people.get(0).unwrap_or_default().is_missing());
    assert_eq!(host.questions.load(SeqCst), before);
    assert_eq!(Arc::strong_count(&host), 1, "the engine lets go of the host");
}

#[test]
fn a_client_helper_does_not_run_on_input_that_was_not_read() {
    let mut engine = Engine::new();
    engine.register(Helper::new(&["send"]).on_any(|_, _| panic!("it must not be called")));
    let host = Arc::new(TestHost { fail_at: 2, ..TestHost::new(&people()) });
    let result = engine.apply_host(host, &expression("send($other)"), None, &Options::default());
    assert!(matches!(result, Err(Error::Host { .. })));
}
