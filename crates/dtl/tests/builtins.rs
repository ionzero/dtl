//! Built-in helpers: where they deliberately differ from DTL 6.0, and what
//! depends on the host.

mod support;

use dtl::values::from_json;
use dtl::{Engine, Options, Value};
use serde_json::{json, Value as Json};
use support::show;

#[track_caller]
fn check(source: &str, expected: Json) {
    check_with(source, expected, &Options::default());
}

#[track_caller]
fn check_with(source: &str, expected: Json, options: &Options) {
    let transform = Value::text(format!("(: {source} :)"));
    let input = from_json(json!({"name": "Jo", "b": {"z": 1, "a": 2}}));
    let result = Engine::new().apply(&input, &transform, None, options).unwrap();
    assert_eq!(show(&result), expected, "{source}");
}

fn undefined() -> Json {
    json!("undefined")
}

#[test]
fn every_builtin_exists_and_is_documented() {
    let engine = Engine::new();
    for name in engine.helper_names() {
        assert!(dtl::syntax::is_builtin(name), "{name} is not listed in dtl-syntax");
        let helper = engine.helper(name).unwrap();
        let complete =
            ![&helper.syntax, &helper.returns, &helper.description].iter().any(|t| t.is_empty());
        assert!(complete, "{name} is not documented");
    }
    assert_eq!(engine.helper_names().len(), 133);
}

#[test]
fn every_example_works() {
    let engine = Engine::new();
    let mut count = 0;
    for name in engine.helper_names() {
        let helper = engine.helper(name).unwrap();
        assert!(name.starts_with("math.") || !helper.examples.is_empty(), "{name} has no example");
        for example in &helper.examples {
            let transform = Value::text(format!("(: {example} :)"));
            let result = engine.apply(&Value::Null, &transform, None, &Options::default());
            assert!(!result.unwrap().is_missing(), "{example}");
            count += 1;
        }
    }
    assert!(count > 100);
}

#[test]
fn missing_and_unreadable_input_gives_undefined() {
    check("lc($missing)", undefined());
    check("from_json('{')", undefined());
    check("url_decode('%zz')", undefined());
    check("strftime('%F' 'soon')", undefined());
    check("uuid(5 'name' 'not a uuid')", undefined());
    check("bit_group('abc')", undefined());
    check("hash('crc' 'x')", undefined());
    check("sprintf('%d' 'x')", undefined());
    check("escape('a' '[a')", undefined());
    check("replace($missing 'a' 'b')", undefined());
}

#[test]
fn text_built_from_a_list_follows_the_append_rule() {
    check("join(['a' $missing 'b'] '-')", json!("a--b"));
    check("join(['a' [1]])", undefined());
    check("template($. 'Hi {$name}{$missing}')", json!("Hi Jo"));
    check("template($. 'Hi {$b}')", undefined());
    check(r"template($. '\\{$name}')", json!("{$name}"));
}

#[test]
fn positions_count_from_the_end_when_negative() {
    check("substr('hello' (0-3))", json!("llo"));
    check("substr('hello' 1 (0-1))", json!("ell"));
    check("slice([1 2 3] (0-2))", json!([2, 3]));
    check("tail([1 2 3] 0)", json!([]));
    check("extract([1 2 3] (0-1))", json!([3]));
    check("segment([1 2 3] 2)", json!([[1, 2], [3]]));
    check("segment([1 2 3] 2 1 99)", json!([[2, 3]]));
}

#[test]
fn halves_round_away_from_zero() {
    check("[math.round(2.5) math.round((0-2.5)) tofixed(1.005 2)]", json!([3, -3, 1.01]));
    check("tofixed(2 2 true)", json!("2.00"));
}

#[test]
fn sorting() {
    check("sort([10 9 'b' $missing 'B' 1])", json!([1, 9, 10, "B", "b", null]));
    check("sort([1 2 3] '(: $b <=> $a :)')", json!([3, 2, 1]));
    check("sort([3 1 2] '(: 1 :)') & sort([3 1 2] '(: $missing :)')", json!([2, 1, 3, 3, 1, 2]));
    check("sort_by([{('n' 2)} {('n' 1)}] '(: $n :)')", json!([{"n": 1}, {"n": 2}]));
}

#[test]
fn lists_and_objects() {
    check("map($b '(: $index & $item :)')", json!(["a2", "z1"]));
    check("keys($b)", json!(["z", "a"]));
    check("map([1 2] '(: $item * $extra :)' 5)", json!([5, 10]));
    check("group([1 2 3] '(: ?($item > 1 `big` $missing) :)')", json!({"big": [2, 3]}));
    check(
        "inject({('a' [1])} {('a.+' [2 3]) ('b.0.c' 4)})",
        json!({"a": [1, 2, 3], "b": [{"c": 4}]}),
    );
    check("inject({} {(escape('a.b') 1)})", json!({"a.b": 1}));
    check("unflatten({('a.0' 1) ('a.x' 2)})", json!({"a": {"0": 1, "x": 2}}));
    check("member(['true' true] true) && member([1] '1')", json!(true));
}

#[test]
fn the_host_supplies_time_and_chance() {
    let options = Options {
        clock: &|| 1_446_002_614_265,
        random: &|bytes| bytes.fill(7),
        timezone: Some("America/Denver"),
        ..Options::default()
    };
    check_with("now()", json!(1_446_002_614_265_i64), &options);
    check_with("strftime('%F %T' now())", json!("2015-10-27 21:23:34"), &options);
    check_with("strftime('%F %T %z' now() '+0100')", json!("2015-10-28 04:23:34 +0100"), &options);
    check_with("strftime('%s' [2012 7 1])", json!("1341122400"), &options);
    check_with("uuid()", json!("07070707-0707-4707-8707-070707070707"), &options);
    // 0x0707070707070707 leaves 5 when divided by 26, and 1 when divided by 10.
    check_with("random_string('a#')", json!("f1"), &options);
}

#[test]
fn random_values_stay_in_range() {
    let source =
        "math.max(map(1..500 '(: rand(6) :)')) == 5 && math.min(map(1..500 '(: rand(6) :)')) == 0";
    check(source, json!(true));
    check("random_string('aA#F') =~ /^[a-z][A-Z][0-9][0-9a-f]$/", json!(true));
    check(
        "uuid(1) =~ /^[0-9a-f]{8}-[0-9a-f]{4}-1[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/",
        json!(true),
    );
}
