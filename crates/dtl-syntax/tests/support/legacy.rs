//! Writes a DTL 6.0 syntax tree, stored as JSON, in the same text form as
//! [`super::render`].

use super::render::{show_number, Style};
use serde_json::Value;

pub fn render(node: &Value, style: Style) -> String {
    let show = |node: &Value| render(node, style);
    if node.get("$t").is_some() {
        return "undefined".into();
    }
    match node {
        Value::Array(items) => return format!("[{}]", show_all(items, style)),
        Value::Object(_) => {}
        plain => return literal(plain),
    }
    let args = node["args"].as_array();
    match node["type"].as_str().unwrap() {
        "literal" => literal(&node["value"]),
        "variable" => {
            let sign = if node["internal"] == true { "@" } else { "$" };
            format!("{sign}{}", path(&node["keys"], style))
        }
        "helper" => {
            format!("{}<{}>", node["helper_name"].as_str().unwrap(), show_all(args.unwrap(), style))
        }
        "operation" => operation(node["op"].as_str().unwrap(), args.unwrap(), style, &show),
        other => panic!("unknown node type {other}"),
    }
}

fn operation(op: &str, args: &[Value], style: Style, show: &dyn Fn(&Value) -> String) -> String {
    match op {
        "()" => show(&args[0]),
        "[]" => show(&args[0]),
        "{}" => match args[0].as_array() {
            Some(entries) => format!("{{{}}}", show_all(entries, style)),
            None => format!("{{{}}}", show(&args[0])),
        },
        ":" => format!("pair<{} {}>", show(&args[0]), show(&args[1])),
        "[.]" => format!("<{}>{}", show(&args[0]), path(&args[1], style)),
        "//" => format!("/{:?}/{}", args[0].as_str().unwrap(), args[1].as_str().unwrap()),
        "!" => style.group(format!("! {}", show(&args[0]))),
        ".." => {
            // A missing step was stored as a bare 1.
            let step = if args[2] == 1 { String::new() } else { format!(" : {}", show(&args[2])) };
            style.group(format!("{} .. {}{step}", show(&args[0]), show(&args[1])))
        }
        "&" if args[0].is_string() => embedded_variable(args, style, show),
        _ => style.group(format!("{} {op} {}", show(&args[0]), show(&args[1]))),
    }
}

/// `a$b c` was stored as `"a" & ($b & "c")`, with bare strings as arguments.
fn embedded_variable(args: &[Value], style: Style, show: &dyn Fn(&Value) -> String) -> String {
    let inner = args[1]["args"].as_array().unwrap();
    let start = style.group(format!("{} & {}", show(&args[0]), show(&inner[0])));
    if inner[1] == "" {
        start
    } else {
        style.group(format!("{start} & {}", show(&inner[1])))
    }
}

fn literal(value: &Value) -> String {
    match value {
        Value::Bool(value) => value.to_string(),
        Value::Number(value) => show_number(value.as_f64().unwrap()),
        Value::String(value) => format!("{value:?}"),
        _ => "undefined".into(),
    }
}

fn path(keys: &Value, style: Style) -> String {
    let is_name = |key: &Value| key["type"] == "literal" && key["value"].is_string();
    keys.as_array()
        .unwrap()
        .iter()
        .map(|key| match key {
            Value::String(name) => format!(".{name:?}"),
            key if is_name(key) => format!(".{:?}", key["value"].as_str().unwrap()),
            key => format!(".[{}]", render(key, style)),
        })
        .collect()
}

fn show_all(items: &[Value], style: Style) -> String {
    items.iter().map(|item| render(item, style)).collect::<Vec<_>>().join(" ")
}
