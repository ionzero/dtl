//! How a helper's function is chosen by the type of its first argument.

mod support;

use dtl::values::{from_json, Kind};
use dtl::{Context, Engine, Error, Helper, Options, Value};
use serde_json::{json, Value as Json};
use support::show;

fn says(text: &'static str) -> impl Fn(&Context, &[Value]) -> Result<Value, Error> {
    move |_, _| Ok(Value::text(text))
}

fn run(engine: &Engine, source: &str) -> Json {
    let transform = Value::text(format!("(: {source} :)"));
    let input = from_json(json!({"none": null}));
    show(&engine.apply(&input, &transform, None, &Options::default()).unwrap())
}

#[test]
fn an_exact_type_is_chosen_before_any() {
    let mut engine = Engine::new();
    let pick = Helper::new(&["pick"]).on_any(says("any")).on(Kind::Text, says("text"));
    engine.register(pick.on_each(&[Kind::Number, Kind::Undefined], says("number or nothing")));
    assert_eq!(run(&engine, "pick('a')"), "text");
    assert_eq!(run(&engine, "pick(1)"), "number or nothing");
    assert_eq!(run(&engine, "pick([1])"), "any");
    for missing in ["pick()", "pick($missing)", "pick($none)"] {
        assert_eq!(run(&engine, missing), "number or nothing", "{missing}");
    }
}

#[test]
fn without_any_the_argument_is_coerced_in_the_order_given() {
    let mut engine = Engine::new();
    let echo = |_: &Context, args: &[Value]| Ok(args[0].clone());
    engine.register(Helper::new(&["number_first"]).on(Kind::Number, echo).on(Kind::Array, echo));
    engine.register(Helper::new(&["text_only"]).on(Kind::Text, echo));
    assert_eq!(run(&engine, "number_first('5')"), json!(5));
    assert_eq!(run(&engine, "number_first('x')"), json!(["x"]));
    assert_eq!(run(&engine, "text_only(5)"), json!("5"));
    assert_eq!(run(&engine, "text_only([5])"), json!("undefined"));
    assert_eq!(run(&engine, "text_only($missing)"), json!("undefined"));
}

#[test]
fn a_type_can_be_added_to_an_existing_helper() {
    let mut engine = Engine::new();
    engine.register(
        Helper::new(&["num"])
            .on(Kind::Boolean, |_, args| Ok(Value::from(i64::from(args[0].is_true())))),
    );
    assert_eq!(run(&engine, "[num(true) num('7') num('x')]"), json!([1, 7, null]));
    assert_eq!(run(&engine, "#(true)"), json!(1), "other names follow");
}

#[test]
fn a_type_can_be_replaced() {
    let mut engine = Engine::new();
    engine.register(Helper::new(&["pick"]).on(Kind::Text, says("old")).on_any(says("any")));
    engine.register(Helper::new(&["pick"]).on(Kind::Text, says("new")));
    assert_eq!(run(&engine, "[pick('a') pick(1)]"), json!(["new", "any"]));
}
