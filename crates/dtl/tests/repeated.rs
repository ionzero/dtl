//! Transforms that a helper runs for each item. They take a shorter way than others, which
//! must not change what they do.

use dtl::values::{from_json, to_json};
use dtl::{Engine, Error, Options, Value};
use serde_json::{json, Value as Json};

fn run(transforms: Json) -> Result<Json, Error> {
    let result = Engine::new().apply(
        &Value::Undefined,
        &from_json(transforms),
        None,
        &Options::default(),
    )?;
    Ok(to_json(&result).unwrap_or_default())
}

#[test]
fn a_transform_can_be_an_expression_a_name_or_an_object() {
    let transforms = json!({
        "out": [
            "(: map([1 2] '(: $item + 1 :)') :)",
            "(: map([1 2] 'more') :)",
            "(: map([1 2] '$more') :)",
            "(: map([1 2] 'parts.more') :)",
            "(: map([1 2] 'nested') :)",
            "(: map([1 2] 'just text') :)"
        ],
        "more": "(: $item + 1 :)",
        "parts": {"more": "(: $item + 1 :)"},
        "nested": {"more": "(: $item + 1 :)"}
    });
    let expected = json!([
        [2, 3],
        [2, 3],
        [2, 3],
        [2, 3],
        [{"more": 2}, {"more": 3}],
        [null, null]
    ]);
    assert_eq!(run(transforms).unwrap(), expected);
}

#[test]
fn a_mistake_only_matters_if_there_are_items() {
    assert_eq!(run(json!("(: map([] '(: 1 + :)') :)")).unwrap(), json!([]));
    assert!(matches!(run(json!("(: map([1] '(: 1 + :)') :)")), Err(Error::Parse { .. })));
    // The change has a mistake too, but there is nothing to change.
    let unused = "(: grep([1] '(: false :)' '(: 1 + :)') :)";
    assert_eq!(run(json!(unused)).unwrap(), json!([]));
}

#[test]
fn internal_values_are_there_when_asked_for() {
    let computed = "(: map(['a'] \"(: @['al' & 'l'] :)\") :)";
    assert_eq!(run(json!(computed)).unwrap(), json!([["a"]]));
    let parts = "(: map(['a' 'b'] '(: [@index length(@all) @nothing] :)') :)";
    assert_eq!(run(json!(parts)).unwrap(), json!([[0, 2, null], [1, 2, null]]));
    let nested = "(: map([[5]] \"(: map($item '(: [@index $item] :)') :)\") :)";
    assert_eq!(run(json!(nested)).unwrap(), json!([[[0, 5]]]));
}

/// Runs a transform, and gives the warnings too.
fn run_with_warnings(engine: &Engine, input: Json, transforms: Json) -> (Json, Vec<String>) {
    let warnings = std::sync::Mutex::new(Vec::new());
    let warn = |advice: &str| warnings.lock().unwrap().push(advice.to_string());
    let options = Options { warn: &warn, ..Options::default() };
    let result = engine.apply(&from_json(input), &from_json(transforms), None, &options).unwrap();
    (to_json(&result).unwrap_or_default(), warnings.into_inner().unwrap())
}

#[test]
fn old_names_work_and_give_a_warning() {
    let engine = Engine::new();
    let list = json!(["a", "b"]);
    let old = json!("(: map($. '(: $index & length($all) & $item :)') :)");
    let advice =
        "$index and $all are deprecated, use @index and @all: (: $index & length($all) & $item :)";
    let expected = (json!(["02a", "12b"]), vec![advice.to_string()]);
    assert_eq!(run_with_warnings(&engine, list.clone(), old.clone()), expected);
    // Once is enough.
    assert_eq!(run_with_warnings(&engine, list.clone(), old).1, Vec::<String>::new());

    // In an object there can be several expressions, and only some use the old names.
    let template = json!({
        "out": "(: map($. 'row') :)",
        "row": {"at": "(: $index :)", "item": "(: $item :)", "new": ["(: @index :)", "(: $all.0 :)"]}
    });
    let rows = json!([
        {"at": 0, "item": "a", "new": [0, "a"]},
        {"at": 1, "item": "b", "new": [1, "a"]}
    ]);
    let advice = [
        "$index is deprecated, use @index: (: $index :)",
        "$all is deprecated, use @all: (: $all.0 :)",
    ];
    assert_eq!(
        run_with_warnings(&engine, list, template),
        (rows, advice.map(String::from).to_vec())
    );
}

#[test]
fn a_field_that_has_an_old_name_gives_no_warning() {
    let engine = Engine::new();
    let input = json!({"index": 5, "all": [2, 1], "rows": [{"index": 7}]});
    for (source, expected) in [
        ("$index + $all.0", json!(7)),
        ("map($rows '(: $item.index :)')", json!([7])),
        ("$rows.0 -> '(: $index :)'", json!(7)),
        ("sort_by($rows '(: $index :)').0.index", json!(7)),
        // All of the input has the old names in it, and what uses it is not known.
        ("map([1] '(: $. :)')", json!([{"index": 0, "all": [1], "item": 1}])),
        ("map([1] \"(: transform('(: $index :)') :)\")", json!([0])),
    ] {
        let result = run_with_warnings(&engine, input.clone(), json!(format!("(: {source} :)")));
        assert_eq!(result, (expected, vec![]), "{source}");
    }
}
