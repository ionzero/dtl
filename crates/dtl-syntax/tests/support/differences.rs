//! The deliberate differences between this parser and the one in DTL 6.0.

use serde_json::Value;

/// Names the rule that explains why a tree changed or is no longer accepted.
/// Returns `None` for a difference nobody intended.
pub fn reason(source: &str, legacy: &Value) -> Option<&'static str> {
    if has_operation(legacy, "~") {
        return Some("the ~ operator, which never worked, is gone");
    }
    if has_regex_touching_a_value(source) && has_operation(legacy, "//") {
        return Some("a slash that touches the value before it is division");
    }
    if has_signed_text(legacy) {
        return Some("a sign can only be part of a number");
    }
    if has_operation(legacy, "[.]") {
        return Some("a path after parentheses must start with . or [");
    }
    if source.matches("..").count() > 1 && has_operation(legacy, "..") {
        return Some("a range cannot end in another range");
    }
    if source.contains("->") {
        return Some("-> has its own precedence level");
    }
    if source.contains('{') || source.contains('}') {
        return Some("braces must be balanced and are never bare text");
    }
    None
}

fn has_operation(node: &Value, op: &str) -> bool {
    match node {
        Value::Array(items) => items.iter().any(|item| has_operation(item, op)),
        Value::Object(fields) => {
            node["op"] == op || fields.values().any(|field| has_operation(field, op))
        }
        _ => false,
    }
}

/// Finds `-$a` and the like, which 6.0 read as the text "-" joined to `$a`.
fn has_signed_text(node: &Value) -> bool {
    match node {
        Value::Array(items) => items.iter().any(has_signed_text),
        Value::Object(fields) => {
            let text = node["args"][0].as_str().unwrap_or("");
            let signed = node["op"] == "&" && text.starts_with(['-', '+']);
            signed || fields.values().any(has_signed_text)
        }
        _ => false,
    }
}

fn has_regex_touching_a_value(source: &str) -> bool {
    let opens_value = |c: char| c.is_whitespace() || "([{,/=:!".contains(c);
    source.char_indices().any(|(at, c)| {
        c == '/' && source[..at].chars().next_back().is_some_and(|before| !opens_value(before))
    })
}
