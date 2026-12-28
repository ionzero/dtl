//! The specification's rules for truth, coercion, equality, order and JSON.

use dtl_values::bytes::Encoding;
use dtl_values::{compare, default_order, equal, from_json, to_json, Coerced, Coercer, Value};
use serde_json::{json, Value as Json};
use std::cmp::Ordering;

const RELAXED: Coercer = Coercer { tetchy: false };
const TETCHY: Coercer = Coercer { tetchy: true };

fn v(json: Json) -> Value {
    from_json(json)
}

fn bytes(bytes: &[u8]) -> Value {
    Value::bytes(bytes)
}

#[test]
fn truth() {
    for value in [json!(null), json!(false), json!(0), json!(0.0), json!("")] {
        assert!(!v(value.clone()).is_true(), "{value}");
    }
    for value in [json!(true), json!(-1), json!("0"), json!([]), json!({}), json!(" ")] {
        assert!(v(value.clone()).is_true(), "{value}");
    }
    assert!(!Value::Undefined.is_true() && bytes(b"").is_true());
}

#[test]
fn coercing_to_a_number() {
    assert_eq!(RELAXED.number(&v(json!("0xff"))), Ok(Coerced::Usable(255.into())));
    assert_eq!(RELAXED.number(&v(json!(null))), Ok(Coerced::Missing));
    for value in [json!("abc"), json!(true), json!([1]), json!({})] {
        assert_eq!(RELAXED.number(&v(value.clone())), Ok(Coerced::Unusable), "{value}");
    }
}

#[test]
fn coercing_to_text() {
    let text = |value| RELAXED.text(&value).unwrap();
    assert_eq!(text(v(json!(1.5))), Coerced::Usable("1.5".into()));
    assert_eq!(text(v(json!(true))), Coerced::Usable("true".into()));
    assert_eq!(text(bytes("é".as_bytes())), Coerced::Usable("é".into()));
    assert_eq!(text(bytes(&[0xff])), Coerced::Unusable);
    assert_eq!(text(v(json!([1]))), Coerced::Unusable);
}

#[test]
fn coercing_to_bytes() {
    let to = |value| RELAXED.bytes(&v(value)).unwrap();
    assert_eq!(to(json!("hi")), Coerced::Usable(b"hi".as_slice().into()));
    assert_eq!(to(json!([104, 105])), Coerced::Usable(b"hi".as_slice().into()));
    for value in [json!(5), json!([256]), json!([-1]), json!([1.5]), json!(["1"])] {
        assert_eq!(to(value.clone()), Coerced::Unusable, "{value}");
    }
}

#[test]
fn coercing_to_collections() {
    assert_eq!(RELAXED.array(&v(json!(7))).len(), 1);
    assert_eq!(RELAXED.array(&Value::Undefined).len(), 0);
    assert!(matches!(RELAXED.object(&Value::Undefined), Ok(Coerced::Usable(_))));
    assert!(matches!(RELAXED.object(&v(json!([1]))), Ok(Coerced::Unusable)));
}

#[test]
fn tetchy_mode_objects_only_to_values_that_are_present_and_unusable() {
    let error = TETCHY.number(&v(json!([1]))).unwrap_err();
    assert_eq!(error.to_string(), "cannot use this array value as number");
    assert_eq!(TETCHY.number(&v(json!("5"))), Ok(Coerced::Usable(5.into())));
    assert_eq!(TETCHY.number(&Value::Undefined), Ok(Coerced::Missing));
}

#[test]
fn equality_follows_the_type_on_the_left() {
    let eq = |left, right| equal(&v(left), &v(right), RELAXED).unwrap();
    assert!(eq(json!(5), json!("5.0")) && !eq(json!("5"), json!(5.5)) && eq(json!("5"), json!(5)));
    assert!(!eq(json!(true), json!(1)) && !eq(json!(true), json!("true")));
    assert!(eq(json!(null), json!(null)) && !eq(json!(null), json!(0)));
    assert!(eq(json!([1, {"a": 2}]), json!([1.0, {"a": 2}])) && !eq(json!([1]), json!(["1"])));
    assert!(eq(json!({"a": 1, "b": 2}), json!({"b": 2, "a": 1})));
    assert!(!eq(json!([1]), json!(1)) && !eq(json!([]), json!(null)));
    assert!(equal(&bytes(b"hi"), &v(json!("hi")), RELAXED).unwrap());
}

#[test]
fn comparison_follows_the_type_on_the_left() {
    let order = |left, right| compare(&v(left), &v(right), RELAXED).unwrap();
    assert_eq!(order(json!("a"), json!("B")), Some(Ordering::Greater));
    assert_eq!(order(json!("9"), json!(18)), Some(Ordering::Greater));
    assert_eq!(order(json!(9), json!("18")), Some(Ordering::Less));
    assert_eq!(order(json!("\u{ffff}"), json!("😀")), Some(Ordering::Less));
    for (left, right) in [(json!(1), json!("a")), (json!([1]), json!([2])), (json!(null), json!(1))]
    {
        assert_eq!(order(left, right), None);
    }
}

#[test]
fn default_order_places_every_value() {
    let mut list: Vec<Value> =
        [json!("b"), json!(null), json!(true), json!(10), json!("10"), json!([1]), json!(3)]
            .into_iter()
            .map(v)
            .collect();
    list.sort_by(default_order);
    assert_eq!(to_json(&list.into()), Some(json!([3, 10, "10", "b", true, [1], null])));
}

#[test]
fn json_keeps_numbers_and_key_order_exact() {
    let text = r#"{"b":9007199254740993,"10":0.1,"a":[1,null]}"#;
    let value = v(serde_json::from_str(text).unwrap());
    assert_eq!(to_json(&value).unwrap().to_string(), text);
}

#[test]
fn json_leaves_out_undefined_fields() {
    let list = Value::from(vec![Value::Undefined, bytes(b"hi")]);
    let object = Value::Object(
        [("gone".into(), Value::Undefined), ("list".into(), list)].into_iter().collect(),
    );
    assert_eq!(to_json(&object), Some(json!({"list": [null, "aGk="]})));
    assert_eq!(to_json(&Value::Undefined), None);
}

#[test]
fn encodings_round_trip() {
    let data = [0, 200, 255, 62];
    for name in ["hex", "base64", "base64url", "latin1"] {
        let encoding = Encoding::named(name).unwrap();
        let text = encoding.to_text(&data).unwrap();
        assert_eq!(encoding.to_bytes(&text).unwrap(), data, "{name}");
    }
    assert_eq!(Encoding::Hex.to_bytes("abc"), None);
    assert_eq!(Encoding::Hex.to_bytes("zz"), None);
    assert_eq!(Encoding::Utf8.to_text(&[0xff]), None);
}

#[test]
fn copying_shares_and_building_does_not_disturb_other_copies() {
    let mut list = RELAXED.array(&v(json!([1])));
    let before = list.clone();
    list.extend([v(json!(2))]);
    assert_eq!((before.len(), list.len()), (1, 2));
}
