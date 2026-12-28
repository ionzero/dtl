//! Compares this parser with DTL 6.0 on recorded expressions.
//!
//! `dtl6-suite.jsonl` holds every expression parsed by the DTL 6.0 test suite.
//! `dtl6-mutated.jsonl` holds random edits of those, which are mostly invalid.

mod support;

use dtl_syntax::parse;
use serde_json::Value;
use std::collections::BTreeMap;
use support::render::{render, Style};
use support::{differences, legacy};

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Outcome {
    SameTree,
    BothReject,
    Regrouped,
    NewlyAccepted,
    Explained(&'static str),
}

fn compare(source: &str, legacy_tree: Option<&Value>) -> Outcome {
    let tree = parse(source);
    let Some(expected) = legacy_tree else {
        return if tree.is_ok() { Outcome::NewlyAccepted } else { Outcome::BothReject };
    };
    let matches = |style| {
        tree.as_ref().is_ok_and(|tree| render(tree, style) == legacy::render(expected, style))
    };
    if matches(Style::Grouped) {
        Outcome::SameTree
    } else if matches(Style::Flat) {
        Outcome::Regrouped
    } else {
        let reason = differences::reason(source, expected);
        Outcome::Explained(reason.unwrap_or_else(|| {
            panic!("unexplained difference in {source:?}\n 6.0: {expected}\n now: {tree:?}")
        }))
    }
}

fn compare_all(corpus: &str) -> BTreeMap<Outcome, usize> {
    let mut counts = BTreeMap::new();
    for line in corpus.lines() {
        let case: Value = serde_json::from_str(line).unwrap();
        let outcome = compare(case["source"].as_str().unwrap(), case.get("tree"));
        *counts.entry(outcome).or_default() += 1;
    }
    println!("{counts:#?}");
    counts
}

#[test]
fn suite_expressions_keep_their_meaning() {
    let counts = compare_all(include_str!("corpus/dtl6-suite.jsonl"));
    let expected = [(Outcome::SameTree, 1018), (Outcome::BothReject, 1), (Outcome::Regrouped, 7)];
    assert_eq!(counts, BTreeMap::from(expected));
}

#[test]
fn mutated_expressions_differ_only_on_purpose() {
    compare_all(include_str!("corpus/dtl6-mutated.jsonl"));
}
