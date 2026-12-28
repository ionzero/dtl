//! Checks arithmetic against answers worked out separately with Python's
//! `decimal` and `fractions` modules.

use dtl_values::Number;
use serde_json::Value;

fn calculate(op: &str, a: &Number, b: &Number) -> Option<Number> {
    match op {
        "+" => a.add(b),
        "-" => a.subtract(b),
        "*" => a.multiply(b),
        "/" => a.divide(b),
        "%" => a.remainder(b),
        "^" => a.power(b),
        other => panic!("unknown operator {other}"),
    }
}

#[test]
fn matches_independent_answers() {
    let mut wrong = Vec::new();
    for line in include_str!("corpus/arithmetic.jsonl").lines() {
        let case: [Value; 4] = serde_json::from_str(line).unwrap();
        let [op, a, b, expected] = &case;
        let number = |value: &Value| Number::parse(value.as_str().unwrap()).unwrap();
        let answer = calculate(op.as_str().unwrap(), &number(a), &number(b));
        let answer = answer.map(|number| number.to_string());
        if answer.as_deref() != expected.as_str() {
            wrong.push(format!("{a} {op} {b}\n  expected {expected}\n  got      {answer:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}
