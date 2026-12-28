//! Replays the transforms recorded from the DTL 6.0 test suite.
//!
//! A result must match 6.0 unless it is listed in `conformance/changed.json`, which
//! gives the new result and the reason for it. A result that depends on the time
//! or on chance is listed there as one that varies.

mod support;

use dtl::{Engine, Error, Options, Settings, Value};
use serde_json::Value as Json;
use std::collections::BTreeMap;
use support::{agree, decode, show};

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Outcome {
    Same,
    Changed,
    Varies,
}

fn replay(engine: &Engine, case: &Json, changed: Option<&Json>) -> Outcome {
    let options = Options {
        settings: Some(Settings { tetchy: case["tetchy"] == true, ..Settings::default() }),
        timezone: Some("America/Denver"),
        ..Options::default()
    };
    let (input, transforms) = (decode(&case["input"]), decode(&case["transforms"]));
    let result = engine.apply(&input, &transforms, case["name"].as_str(), &options);
    let is = |result: &Result<Value, Error>, expected: Option<&Json>| match (result, expected) {
        (Err(_), None) => true,
        (Ok(ours), Some(theirs)) => agree(ours, &decode(theirs)),
        _ => false,
    };
    if is(&result, case.get("result")) {
        return Outcome::Same;
    }
    let shown = result.as_ref().map(show);
    let changed = changed.unwrap_or_else(|| panic!("unlisted: {case}\nnow: {shown:?}"));
    if changed["now"] == "varies" && result.is_ok() {
        return Outcome::Varies;
    }
    let expected = Some(&changed["now"]).filter(|now| *now != "error");
    assert!(is(&result, expected), "wrong new result: {changed}\nnow: {shown:?}");
    Outcome::Changed
}

#[test]
fn recorded_transforms_match_6_0_unless_listed() {
    let engine = Engine::new();
    let changes: Vec<Json> =
        serde_json::from_str(include_str!("../../../conformance/changed.json")).unwrap();
    let mut counts = BTreeMap::new();
    for line in include_str!("../../../conformance/cases.jsonl").lines() {
        let case: Json = serde_json::from_str(line).unwrap();
        let expression = case["transforms"].get("out").unwrap_or(&case["transforms"]);
        let changed = changes.iter().find(|change| &change["expression"] == expression);
        *counts.entry(replay(&engine, &case, changed)).or_insert(0) += 1;
    }
    println!("{counts:?}");
    let (same, changed) = (counts[&Outcome::Same], counts[&Outcome::Changed]);
    let different = changes.iter().filter(|change| change["now"] != "varies").count();
    assert_eq!(changed, different, "every listed change should still be needed");
    assert!(same * 100 >= (same + changed) * 95, "fewer than 95% match: {counts:?}");
}
