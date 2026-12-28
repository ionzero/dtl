//! Compares the command with the one in dtl-js 6.0.
//!
//! `js-tool.jsonl` holds command lines and what the JavaScript tool printed for
//! them. `js-libraries.jsonl` holds random YAML, CSV, JSON5 and other input, and
//! what the libraries that the JavaScript tool uses made of it; `null` means
//! that they refused it. Where the two tools differ on purpose is tested in
//! `command.rs`.

mod support;

use serde_json::Value as Json;
use support::dtl;

fn replay(cases: &str) {
    let mut wrong = Vec::new();
    for line in cases.lines() {
        let case: Json = serde_json::from_str(line).unwrap();
        let args = case["args"].as_array().unwrap().iter().map(|arg| arg.as_str().unwrap());
        let result = dtl(&args.collect::<Vec<_>>(), case["input"].as_str().unwrap_or(""));
        let fails = case["fails"] == true || case["output"].is_null();
        let expected = case["output"].as_str().unwrap_or("");
        // Records before the mistake may have been written already.
        let differs = !fails && result.output != expected;
        if differs || (result.code != 0) != fails {
            wrong.push(format!("{line}\n    got {:?} {}", result.output, result.errors));
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn command_lines_give_what_the_javascript_tool_gives() {
    replay(include_str!("js-tool.jsonl"));
}

#[test]
fn files_are_read_and_written_as_the_javascript_libraries_do() {
    replay(include_str!("js-libraries.jsonl"));
}
