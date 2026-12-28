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
