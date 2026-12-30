//! Lists that several threads do together. The result must be that of one thread.

mod support;

use dtl::values::{from_json, to_json, Kind};
use dtl::{Engine, Error, Helper, Options, Settings, Value};
use serde_json::{json, Value as Json};
use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use support::host::TestHost;
use support::{decode, show};

fn settings(threads: usize, batch_size: usize) -> Settings {
    Settings { threads, batch_size, ..Settings::default() }
}

fn fixed(settings: Settings) -> Options<'static> {
    Options {
        settings: Some(settings),
        clock: &|| 1_446_002_614_265,
        random: &|bytes| bytes.fill(7),
        ..Options::default()
    }
}

fn outcome(result: Result<Value, Error>) -> Result<String, String> {
    result.map(|value| show(&value).to_string()).map_err(|error| error.to_string())
}

fn expression(source: &str) -> Value {
    Value::text(format!("(: {source} :)"))
}

/// The recorded DTL 6.0 cases, with every list divided as much as possible.
#[test]
fn recorded_transforms_do_not_change() {
    let engine = Engine::new();
    for line in include_str!("../../../conformance/cases.jsonl").lines() {
        let case: Json = serde_json::from_str(line).unwrap();
        let (input, transforms) = (decode(&case["input"]), decode(&case["transforms"]));
        let name = case["name"].as_str();
        let with = |threads, batch_size| {
            let settings =
                Settings { tetchy: case["tetchy"] == true, ..settings(threads, batch_size) };
            outcome(engine.apply(&input, &transforms, name, &fixed(settings)))
        };
        let alone = with(1, 1);
        assert_eq!(with(4, 1), alone, "{case}");
        assert_eq!(with(2, 2), alone, "{case}");
        let host = Arc::new(TestHost::new(&input));
        let options = fixed(Settings { tetchy: case["tetchy"] == true, ..settings(3, 1) });
        assert_eq!(outcome(engine.apply_host(host, &transforms, name, &options)), alone, "{case}");
    }
}

#[test]
fn every_helper_gives_the_same_with_threads() {
    let engine = Engine::new();
    let items: Vec<Json> = (0..997).map(|at| json!({"id": at, "name": at * 7919 % 1000})).collect();
    let fields: serde_json::Map<_, _> =
        (0..500).map(|at| (format!("k{}", at * 37 % 500), json!(at))).collect();
    let input = from_json(json!({"items": items, "fields": fields, "rows": [items, [], items]}));
    for source in [
        "map($items '(: $item.name & @index :)')",
        "map($items '(: length(@all) :)')",
        "map($items '(: length($all) & $index & $extra :)' 'x')",
        "map($items '(: $. :)').996.index",
        "map($fields '(: @index & $item :)')",
        "grep($items '(: $item.name % 3 == 0 :)')",
        "grep($fields '(: $item % 3 == 0 :)' '(: $item + 1 :)')",
        "group($items '(: $item.name % 10 :)' '(: $item.id :)')",
        "group($items '(: ?($item.id > 9 $nothing $item.id) :)')",
        "sort_by($items '(: $name :)')",
        "first($items '(: $item.name == 5 :)')",
        "reduce($items '(: $memo + $item.name :)' 0)",
        "map($rows \"(: map($item '(: $item.id * 2 :)') :)\")",
        "map($items '(: ?($item.id == 700 nope() $item.id) :)')",
        "map($items '(: ?($item.id == 300 $item.id =~ regex(`(`) ?($item.id == 700 nope() 1)) :)')",
    ] {
        let run =
            |settings| outcome(engine.apply(&input, &expression(source), None, &fixed(settings)));
        let alone = run(settings(1, 1000));
        for (threads, batch_size) in [(2, 1), (4, 10), (8, 996), (3, 1000)] {
            assert_eq!(run(settings(threads, batch_size)), alone, "{source}");
        }
    }
}

/// Two threads that do one small item at a time reach the end of the list at nearly the same
/// moment. One of them once took the last item, saw that the other had finished, and left it.
#[test]
fn the_last_item_is_never_lost() {
    let engine = Engine::new();
    let transform = expression("map($. '(: $item :)')");
    let input: Vec<Json> = (0..300).map(|at| json!(at)).collect();
    let input = from_json(json!(input));
    for round in 0..3_000 {
        let options = fixed(settings(2, 1));
        let result = engine.apply(&input, &transform, None, &options).unwrap();
        let Value::Array(items) = result else { panic!("not a list") };
        assert_eq!(items.len(), 300, "round {round}");
    }
}

/// A helper that notes which threads call it, and how many at the same time.
#[derive(Default)]
struct Watch {
    threads: Mutex<HashSet<std::thread::ThreadId>>,
    now: AtomicUsize,
    most: AtomicUsize,
}

fn watched_engine(watch: &Arc<Watch>) -> Engine {
    let mut engine = Engine::new();
    let watch = watch.clone();
    engine.register(Helper::new(&["work"]).on(Kind::Number, move |_, args| {
        let now = watch.now.fetch_add(1, SeqCst) + 1;
        watch.most.fetch_max(now, SeqCst);
        watch.threads.lock().unwrap().insert(std::thread::current().id());
        std::thread::sleep(Duration::from_millis(1));
        watch.now.fetch_sub(1, SeqCst);
        Ok(args[0].clone())
    }));
    engine
}

#[test]
fn lists_inside_lists_share_the_threads() {
    let watch = Arc::new(Watch::default());
    let engine = watched_engine(&watch);
    // Four rows are not many, but what is inside them is.
    let transform = expression("map(1..4 \"(: map(1..40 '(: work($item) :)') :)\")");
    let options = fixed(settings(4, 5));
    engine.apply(&Value::Undefined, &transform, None, &options).unwrap();
    assert_eq!(watch.most.load(SeqCst), 4);
    // Every row is a batch of its own here, and asks for more threads for its items.
    let options = fixed(settings(3, 1));
    watch.most.store(0, SeqCst);
    engine.apply(&Value::Undefined, &transform, None, &options).unwrap();
    assert_eq!(watch.most.load(SeqCst), 3);
}

#[test]
fn runs_at_the_same_time_share_the_threads() {
    let watch = Arc::new(Watch::default());
    let engine = watched_engine(&watch);
    let transform = expression("map(1..50 '(: work($item) :)')");
    // Five threads of the host are more than the limit of three. Only the first ones can get
    // help, before the others come, and not from more than two threads.
    std::thread::scope(|scope| {
        for _ in 0..5 {
            scope.spawn(|| {
                engine.apply(&Value::Undefined, &transform, None, &fixed(settings(3, 1))).unwrap()
            });
        }
    });
    assert!(watch.most.load(SeqCst) <= 5 + 2);
}

#[test]
fn one_thread_is_the_default() {
    let watch = Arc::new(Watch::default());
    let engine = watched_engine(&watch);
    let transform = expression("map(1..3000 '(: ?($item % 100 1 work($item)) :)')");
    engine.apply(&Value::Undefined, &transform, None, &Options::default()).unwrap();
    assert_eq!(watch.threads.lock().unwrap().len(), 1);
}

#[test]
fn limits_still_apply() {
    let engine = Engine::new();
    let run = |source: &str, settings: Settings| {
        engine.apply(&Value::Undefined, &expression(source), None, &fixed(settings)).unwrap_err()
    };
    let endless = "map(1..100 '(: repeat(1000000000 1 `x`) :)')";
    let limit = Settings { time_limit: Some(Duration::from_millis(50)), ..settings(4, 1) };
    assert!(matches!(run(endless, limit), Error::TimeLimit { .. }));
    let large = "map(1..1000 '(: 1..1000 :)')";
    let limit = Settings { max_total_size: Some(100_000), ..settings(4, 10) };
    assert!(matches!(run(large, limit), Error::TooLarge { .. }));
    let deep = Value::Object(
        [("out", "(: map([1 2 3] 'out') :)")]
            .into_iter()
            .map(|(name, text)| (name.into(), Value::text(text)))
            .collect(),
    );
    let result = engine.apply(&Value::Undefined, &deep, None, &fixed(settings(4, 1)));
    assert!(matches!(result, Err(Error::TooDeep { limit: 50 })));
}

#[test]
fn a_panic_in_a_helper_of_the_host_goes_on() {
    let mut engine = Engine::new();
    engine.register(Helper::new(&["panic"]).on(Kind::Number, |_, args| {
        assert!(show(&args[0]) != json!(30), "on purpose");
        Ok(args[0].clone())
    }));
    let transform = expression("map(1..100 '(: panic($item) :)')");
    let run = || engine.apply(&Value::Undefined, &transform, None, &fixed(settings(4, 1)));
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).is_err());
    // The engine is still good, and the threads are free again.
    let result = engine.apply(
        &Value::Undefined,
        &expression("map(1..9 '(: 1 :)')"),
        None,
        &fixed(settings(2, 1)),
    );
    assert_eq!(to_json(&result.unwrap()).unwrap(), json!([1, 1, 1, 1, 1, 1, 1, 1, 1]));
}
