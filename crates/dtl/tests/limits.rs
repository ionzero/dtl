//! Limits that keep a bad transform from hanging the process.

mod support;

use dtl::values::from_json;
use dtl::{Engine, Error, Options, Settings, Value};
use serde_json::{json, Value as Json};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};
use support::show;

/// Runs an expression on `$text`, and says how long it took.
fn run(source: &str, text: &str, options: &Options) -> (Result<Json, Error>, Duration) {
    let input = from_json(json!({ "text": text }));
    let transform = Value::text(format!("(: {source} :)"));
    let engine = Engine::new();
    let start = Instant::now();
    let result = engine.apply(&input, &transform, None, options);
    (result.map(|value| show(&value)), start.elapsed())
}

/// Patterns and texts that would take from seconds to centuries.
fn runaways() -> Vec<(&'static str, String)> {
    let long = format!("b c z {} b!z", "a".repeat(200_000));
    vec![
        ("(a+)+$", format!("{}!", "a".repeat(60))),
        (r"^(\w+\s?)*$", format!("{}!", "word ".repeat(30))),
        ("(?:a|aa)+$", format!("{}b", "a".repeat(100_000))),
        (r"(a{0,60000})\1!b", long.clone() + "b"),
        (r"(a+)\1\1x|(a*)b\2z", long.clone() + "x"),
        (r"(?=.*(.)\1.*b)a+z", long.clone()),
        (r"(?i)(\w{1,50000})!\1", long.clone()),
        ("(.+)+[^a]z$", long.clone() + "!"),
        ("a[ab]*$", format!("{}c", "a".repeat(300_000))),
        ("(?s).{0,60000}q", format!("{}cq!", "a".repeat(300_000)).replace("cq!", "c")),
    ]
}

#[test]
fn a_runaway_regex_stops_near_its_limit() {
    let options = Options::default();
    let mut stopped = 0;
    for (pattern, text) in runaways() {
        for source in [
            "$text =~ regex('P')",
            "replace($text regex('P' 'g') '')",
            "split($text regex('P'))",
            "match($text regex('P'))",
        ] {
            let source = source.replace('P', &pattern.replace('\\', "\\\\"));
            let (result, took) = run(&source, &text, &options);
            assert!(took < Duration::from_millis(400), "{source} took {took:?}");
            match result {
                Err(Error::RegexTimeLimit { .. }) => stopped += 1,
                Err(other) => panic!("{source}: {other}"),
                Ok(_) => {}
            }
        }
    }
    println!("{stopped} searches stopped");
    assert!(stopped >= 32, "only {stopped} searches needed stopping");
}

#[test]
fn a_heavy_regex_is_fine_if_the_host_allows_the_time() {
    let text = format!("{}c", "a".repeat(20_000));
    let source = "$text =~ /a[ab]*$/";
    let short = Options::from(Settings {
        regex_time_limit: Some(Duration::from_millis(1)),
        ..Settings::default()
    });
    assert!(matches!(run(source, &text, &short).0, Err(Error::RegexTimeLimit { .. })));
    let long = Options::from(Settings {
        regex_time_limit: Some(Duration::from_secs(60)),
        ..Settings::default()
    });
    assert_eq!(run(source, &text, &long).0, Ok(json!(false)));
}

#[test]
fn many_quick_matches_are_not_a_runaway() {
    // Far more than 100 ms in all, but each is quick.
    let source = "length(grep(1..300000 '(: $item =~ /^[0-9]*7$/ :)'))";
    assert_eq!(run(source, "", &Options::default()).0, Ok(json!(30_000)));
}

#[test]
fn the_whole_run_can_be_limited() {
    let limit = Duration::from_millis(50);
    let options = Options::from(Settings { time_limit: Some(limit), ..Settings::default() });
    for source in [
        "map(1..1000000 '(: map(1..1000000 \"(: 1 :)\") :)')",
        "repeat(1000000000000 1 'x')",
        "repeat(1000000000000 1 '(: $. :)')",
        "sort(1..1000000 '(: $b <=> $a :)')",
        "map(1..1000000 '(: $item & \"\" =~ /x/ :)')",
    ] {
        let (result, took) = run(source, "", &options);
        assert_eq!(result, Err(Error::TimeLimit { limit }), "{source}");
        assert!(took < Duration::from_secs(1), "{source} took {took:?}");
    }
    let (result, _) = run("$text =~ /(a+)+$/", &format!("{}!", "a".repeat(60)), &options);
    assert_eq!(result, Err(Error::TimeLimit { limit }));
}

#[test]
fn huge_patterns_are_refused_quickly() {
    let nested = format!("{}a{}", "(".repeat(100_000), ")".repeat(100_000));
    let repeated = "(((a{1,200}){1,200}){1,200}){1,200}".to_string();
    for pattern in [nested, repeated, "a|".repeat(500_000)] {
        let (result, took) = run("regex($text)", &pattern, &Options::default());
        assert_eq!(result, Ok(json!("undefined")));
        assert!(took < Duration::from_millis(500), "took {took:?}");
    }
}

#[test]
fn another_thread_can_stop_a_run() {
    let stop = AtomicBool::new(false);
    let is_stopped = || stop.load(Relaxed);
    let options = Options { stop: &is_stopped, ..Options::default() };
    let (result, took) = std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(50));
            stop.store(true, Relaxed);
        });
        run("repeat(1000000000000 1 '(: $. + 1 :)')", "", &options)
    });
    assert!(matches!(result, Err(Error::Stopped)), "{result:?}");
    assert!(took < Duration::from_secs(2), "{took:?}");
}
