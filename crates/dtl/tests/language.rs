//! The specification's rules, as results.

mod support;

use dtl::values::{from_json, Array};
use dtl::{Engine, Error, Options, Value};
use serde_json::{json, Value as Json};
use support::{agree, show};

fn run(source: &str, input: Json) -> Result<Value, Error> {
    let transform = Value::text(format!("(: {source} :)"));
    Engine::new().apply(&from_json(input), &transform, None, &Options::default())
}

/// Each line is `expression => JSON result`.
#[track_caller]
fn check(input: Json, lines: &str) {
    for line in lines.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let (source, expected) = line.split_once(" => ").unwrap();
        let expected = match expected.trim() {
            "undefined" => Value::Undefined,
            text => from_json(serde_json::from_str(text).unwrap()),
        };
        let result = run(source.trim(), input.clone()).unwrap_or_else(|e| panic!("{source}: {e}"));
        assert!(
            agree(&result, &expected),
            "{source}\n  expected {expected:?}\n  got {}",
            show(&result)
        );
    }
}

#[test]
fn plus_adds_and_never_joins() {
    check(
        json!({"five": 5}),
        r#"
        "5" + 5              => 10
        "a" + "b"            => undefined
        5 + "abc"            => undefined
        [1 2] + 1            => undefined
        true + 1             => undefined
        5 + $missing         => 5
        $missing + 5         => 5
        $missing + $missing  => undefined
        "0xff" + 1           => 256
        5 - $missing         => undefined
        "a" / 1              => undefined
        1 / 0                => undefined
        0.1 + 0.2            => 0.3
        2 ^ 0.5 > 1.414      => true
        (0-$five)            => -5
    "#,
    );
}

#[test]
fn ampersand_appends_by_the_type_of_its_left_side() {
    check(
        json!({}),
        r#"
        [1 2] & 3                         => [1, 2, 3]
        [1] & [2 [3]]                     => [1, 2, [3]]
        &([1 2] 3)                        => [1, 2, 3]
        "n" & 3                           => "n3"
        3 & "n"                           => "3n"
        1 + 2 & "a"                       => "3a"
        $missing & "a" & $missing         => "a"
        "a" & [1]                         => undefined
        &("a" [1] "b")                    => undefined
        {("a" 1)} & {("a" 2) ("b" 3)}     => {"a": 2, "b": 3}
        {("a" 1)} & "b"                   => {"a": 1, "b": "b"}
        from_bytes(to_bytes("a") & "b")   => "ab"
    "#,
    );
}

#[test]
fn comparison_follows_the_left_side() {
    check(
        json!({}),
        r#"
        "9" >= 18                   => true
        num("9") >= 18              => false
        "a" <=> "B"                 => 1
        1 < "a"                     => undefined
        $missing < 1                => undefined
        7 > (2+3) == true           => true
        true == 1                   => false
        "abc" =~ /B/i && "yes"      => "yes"
        $missing =~ /x/             => undefined
        "abc" =~ "b"                => undefined
    "#,
    );
}

#[test]
fn truth_and_choice() {
    check(
        json!({"five": 5}),
        r#"
        ?(($five - 5) "yes" "no")   => "no"
        ?([] "yes" "no")            => "yes"
        ?(false nope())             => undefined
        0 || "x"                    => "x"
        "" && "x"                   => ""
        true || nope()              => true
        false && false || true      => true
        !$missing                   => true
    "#,
    );
}

#[test]
fn paths() {
    let input = json!({"l": [1, 2, {"n": 3}], "o": {"a.b": 4, "7": "seven", "x": null}, "k": "l"});
    check(
        input,
        r#"
        $l[-1].n           => 3
        $l.0               => 1
        $l[$l[0]]          => 2
        $l[9]              => undefined
        $l[0.5]            => undefined
        $o['a.b']          => 4
        $o[7]              => "seven"
        $o.x               => undefined
        $o.x.y.z           => undefined
        $[$k][0]           => 1
        $[['l.0']]         => 1
        ({("a" 1)}).a      => 1
        $l.length          => undefined
        @index             => undefined
    "#,
    );
}

#[test]
fn ranges_and_objects() {
    check(
        json!({"pairs": [["a", 1], ["b", 2]]}),
        r#"
        1..3                    => [1, 2, 3]
        3..1                    => [3, 2, 1]
        0..1:0.5                => [0, 0.5, 1]
        1..$missing             => []
        {$pairs}                => {"a": 1, "b": 2}
        {("z" 0) $pairs}        => {"z": 0, "a": 1, "b": 2}
        {($missing 1) (2 3)}    => {"2": 3}
        {}                      => {}
    "#,
    );
}

#[test]
fn helpers_that_inspect_and_convert() {
    check(
        json!({}),
        r#"
        length("😀")                     => 1
        length(to_bytes("😀"))           => 4
        length($missing)                 => 0
        empty(0)                         => false
        empty({})                        => true
        num("1e3")                       => 1000
        num("12abc")                     => undefined
        from_bytes(to_bytes("ff" "hex")) => undefined
        to_bytes("x" "nope")             => undefined
        typeof(/a/)                      => "regex"
        typeof(to_bytes("a"))            => "bytes"
        regex("(")                       => undefined
        "aB" =~ regex("b" "i")           => true
    "#,
    );
}

#[test]
fn objects_keep_the_order_of_their_keys() {
    let result = run("{('b' 1) ('10' 2) ('a' 3)}", json!({})).unwrap();
    assert_eq!(show(&result).to_string(), r#"{"b":1,"10":2,"a":3}"#);
}

#[test]
fn a_result_does_not_change_when_it_is_built_on() {
    let list = Array::from(vec![Value::from(1)]);
    let input = Value::Array(list.clone());
    let transform = Value::text("(: $. & 2 & 3 :)");
    Engine::new().apply(&input, &transform, None, &Options::default()).unwrap();
    assert_eq!(list.len(), 1);
}

#[test]
fn a_path_can_follow_a_helper() {
    check(
        json!({"list": [{"id": 1, "kind": 3}, {"id": 2, "kind": 3}, {"id": 3, "kind": 4}]}),
        r#"
        group($list '(: $item.kind :)').3[1].id               => 2
        length(group($list '(: $item.kind :)').3)             => 2
        first($list '(: $item.id > 1 :)').id + 10             => 12
        sort_by($list '(: 0 - $.id :)')[0].id                 => 3
        map($list '(: $item.id :)')[-1]                       => 3
        first($list '(: $item.id > 9 :)').id                  => undefined
        length($list).id                                      => undefined
        "#,
    );
}
