//! Input written to exhaust the stack or the clock must fail quickly instead.

use dtl_syntax::parse;
use std::time::{Duration, Instant};

/// Runs on the 2 MB stack that server threads usually have.
fn on_a_small_stack(source: String) -> Result<(), String> {
    let run = move || parse(&source).map(drop).map_err(|error| error.message);
    std::thread::Builder::new().stack_size(2 << 20).spawn(run).unwrap().join().unwrap()
}

#[test]
fn deep_nesting_is_refused() {
    for opening in ["(", "[", "{", "!", "$a[", "f(", "2^", "[(", "{["] {
        let error = on_a_small_stack(opening.repeat(50_000)).unwrap_err();
        assert_eq!(error, "expression is nested too deeply", "{opening}");
    }
}

#[test]
fn ordinary_nesting_is_allowed() {
    on_a_small_stack(format!("{}1{}", "(".repeat(90), ")".repeat(90))).unwrap();
}

#[test]
fn long_chains_are_allowed() {
    for link in ["1 + ", "$a & ", "$a || ", "1 < "] {
        on_a_small_stack(format!("{}1", link.repeat(100_000))).unwrap();
    }
}

#[test]
fn parsing_time_grows_gently() {
    let sources = [
        format!("{}1{}", "(".repeat(99), ")".repeat(99)),
        format!("{}1{}", "{[(".repeat(33), " 2)]}".repeat(33)),
        format!("{}$a", "sort([$a ".repeat(40)),
        "a".repeat(20_000),
        "/a".repeat(10_000),
        "$a /b ".repeat(4_000),
        "'".repeat(20_001),
    ];
    for source in sources {
        let start = Instant::now();
        let _ = parse(&source);
        let shown: String = source.chars().take(20).collect();
        assert!(start.elapsed() < Duration::from_secs(2), "{shown}... took {:?}", start.elapsed());
    }
}
