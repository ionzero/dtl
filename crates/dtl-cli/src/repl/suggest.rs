//! Expressions to try, made from the data itself.

use super::complete::step_to;
use super::Session;
use dtl::Value;

/// How far into the data to look.
const MAX_DEPTH: usize = 4;

/// A few expressions that give something for this data.
pub fn suggestions(session: &Session) -> Vec<String> {
    let mut found = Vec::new();
    explore(&session.input, "$", 0, &mut found);
    found.retain(|source| !session.peek(&session.input, source).is_missing());
    found.truncate(5);
    found
}

fn explore(value: &Value, path: &str, depth: usize, found: &mut Vec<String>) {
    let whole = if path == "$" { "$." } else { path };
    match value {
        Value::Array(items) => {
            found.push(format!("length({whole})"));
            match items.get(0) {
                Some(Value::Object(first)) => {
                    let text = first.iter().find(|(_, value)| matches!(value, Value::Text(_)));
                    if let Some((key, _)) = text {
                        found.push(format!("map({whole} \"(: {} :)\")", step_to("$item", &key)));
                    }
                    let number = first.iter().find(|(_, value)| matches!(value, Value::Number(_)));
                    if let Some((key, Value::Number(least))) = number {
                        let test = format!("{} >= {least}", step_to("$item", &key));
                        found.push(format!("grep({whole} \"(: {test} :)\")"));
                    }
                }
                Some(_) => found.push(format!("sort({whole})")),
                None => {}
            }
            if let Some(first) = items.get(0).filter(|_| depth < MAX_DEPTH) {
                explore(&first, &step_to(path, "0"), depth + 1, found);
            }
        }
        Value::Object(fields) => {
            if depth == 0 {
                found.push(format!("keys({whole})"));
            }
            // Lists have the most to show, so they come first.
            let is_list = |value: &Value| matches!(value, Value::Array(_));
            let (lists, others): (Vec<_>, Vec<_>) =
                fields.iter().take(20).partition(|(_, value)| is_list(value));
            for (key, value) in lists.into_iter().chain(others) {
                if depth < MAX_DEPTH {
                    explore(&value, &step_to(path, &key), depth + 1, found);
                }
            }
        }
        Value::Text(_) if depth > 0 => found.push(format!("uc({path})")),
        _ if depth > 0 => found.push(path.to_string()),
        _ => {}
    }
}
