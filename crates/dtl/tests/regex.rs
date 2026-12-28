//! Compares regexes with JavaScript, which DTL 6.0 used. The answers in
//! `corpus/regex.json` came from Node.js. DTL now uses PCRE2, and every
//! difference that the corpus shows is listed here.

mod support;

use dtl::values::from_json;
use dtl::{Engine, Options, Value};
use serde_json::{json, Value as Json};
use support::show;

fn run(source: &str, input: Json) -> Json {
    let transform = Value::text(format!("(: {source} :)"));
    show(&Engine::new().apply(&from_json(input), &transform, None, &Options::default()).unwrap())
}

/// What PCRE2 gives where it differs from JavaScript.
fn difference(pattern: &str, text: &str) -> Option<Json> {
    match pattern {
        // Not valid in PCRE2, so regex() gives undefined.
        "a[^]b" | "[]" | r"\u0041" => Some(json!("undefined")),
        // In PCRE2 this means up to two. In JavaScript it is plain text.
        "a{,2}" => Some(json!(true)),
        // `$` also matches before a line ending at the end of the text.
        "a$" | "^.$" if text == "a\n" => Some(json!(true)),
        // DTL counts Unicode characters. JavaScript sees two here without `u`.
        "^.$" if text == "😀" => Some(json!(true)),
        _ => None,
    }
}

#[test]
fn patterns_match_as_in_javascript_except_where_listed() {
    let corpus: Json = serde_json::from_str(include_str!("corpus/regex.json")).unwrap();
    for case in corpus["patterns"].as_array().unwrap() {
        let (pattern, flags) = (case[0].as_str().unwrap(), &case[1]);
        let answers = case[2].as_str().unwrap().bytes().map(|answer| answer == b'1');
        for (text, javascript) in corpus["texts"].as_array().unwrap().iter().zip(answers) {
            let input = json!({"text": text, "pattern": pattern, "flags": flags});
            let expected = difference(pattern, text.as_str().unwrap());
            let result = run("$text =~ regex($pattern $flags)", input);
            assert_eq!(result, expected.unwrap_or(json!(javascript)), "/{pattern}/{flags} {text}");
        }
    }
}

#[test]
fn lookaround_and_backreferences_work() {
    assert_eq!(run("replace('price: 42 USD' /\\d+(?=\\sUSD)/ 'X')", json!(null)), "price: X USD");
    assert_eq!(run("match('a=1;b=2' /(?<=b=)\\d/)", json!(null)), json!(["2"]));
    assert_eq!(run("replace('the the cat' /(\\w+)\\s\\1/ '$1')", json!(null)), "the cat");
    assert_eq!(run(r"replace('éa' /\x{e9}\K./ 'z')", json!(null)), "éz");
}

#[test]
fn empty_matches_are_found_as_in_perl() {
    assert_eq!(run(r"replace('aaaa' /a\K/g '-')", json!(null)), "a-a-a-a-");
    assert_eq!(run("replace('xaxb' /x*/g '-')", json!(null)), "--a--b-");
    assert_eq!(run("replace('ab' /|a/g '-')", json!(null)), "---b-");
    assert_eq!(run("replace('é😀' /|x/g '-')", json!(null)), "-é-😀-");
}
