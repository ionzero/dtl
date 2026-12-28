//! Checks helpers against other implementations of the same thing.
//!
//! The answers in `corpus/formatting.jsonl` came from Python (dates, sprintf,
//! hashes, encodings and UUIDs) and Node.js (replace, match and split).

mod support;

use dtl::values::from_json;
use dtl::{Engine, Options, Value};
use serde_json::Value as Json;
use support::{agree, show};

#[test]
fn helpers_match_other_implementations() {
    let engine = Engine::new();
    let mut wrong = Vec::new();
    for line in include_str!("corpus/formatting.jsonl").lines() {
        let case: Json = serde_json::from_str(line).unwrap();
        let transform = Value::text(format!("(: {} :)", case["expression"].as_str().unwrap()));
        let input = from_json(case["input"].clone());
        let result = engine.apply(&input, &transform, None, &Options::default()).unwrap();
        if !agree(&result, &from_json(case["result"].clone())) {
            wrong.push(format!("{line}\n    got {}", show(&result)));
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}
