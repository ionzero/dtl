//! Helpers that change or build text.

use super::args::{arg, bounds, optional, text_or_undefined};
use super::{sprintf, Helper};
use crate::run::Context;
use crate::Error;
use dtl_values::{Kind, Value};

pub fn helpers() -> Vec<Helper> {
    vec![
        on_text("lc", |text| text.to_lowercase()),
        on_text("uc", |text| text.to_uppercase()),
        on_text("capitalize", |text| {
            let mut chars = text.chars();
            chars.next().map_or(String::new(), |first| first.to_uppercase().chain(chars).collect())
        }),
        on_text("url_encode", url_encode),
        Helper::new(&["url_decode"]).on(Kind::Text, |context, args| {
            Ok(text_or_undefined(context.text(&args[0])?.and_then(|text| url_decode(&text))))
        }),
        Helper::new(&["explode"]).on(Kind::Text, |context, args| {
            let text = context.text(&args[0])?.unwrap_or_default();
            Ok(context.collect(text.chars().map(|c| Ok(Value::text(c.to_string()))))?.into())
        }),
        Helper::new(&["substr"]).on(Kind::Text, |context, args| {
            let text = context.text(&args[0])?.unwrap_or_default();
            let (start, end) = (context.whole(&arg(args, 1))?, context.whole(&arg(args, 2))?);
            let range = bounds(start, end, text.chars().count());
            let part = text.chars().skip(range.start).take(range.len());
            Ok(Value::text(part.collect::<String>()))
        }),
        Helper::new(&["sprintf"]).on(Kind::Text, |context, args| {
            let format = context.text(&args[0])?.unwrap_or_default();
            // A single list supplies all the values.
            let values = match args {
                [_, Value::Array(values)] => values.iter().collect(),
                _ => args[1..].to_vec(),
            };
            Ok(text_or_undefined(sprintf::sprintf(context, &format, &values)?))
        }),
        Helper::new(&["template", "t"]).on_any(template),
    ]
}

fn on_text(name: &str, change: fn(&str) -> String) -> Helper {
    Helper::new(&[name]).on(Kind::Text, move |context, args| {
        Ok(text_or_undefined(context.text(&args[0])?.map(|text| change(&text))))
    })
}

/// Encodes everything that `encodeURIComponent` does in JavaScript.
fn url_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn url_decode(text: &str) -> Option<String> {
    let mut parts = text.split('%');
    let mut bytes = parts.next()?.as_bytes().to_vec();
    for part in parts {
        let digits = part.get(..2).filter(|d| d.bytes().all(|b| b.is_ascii_hexdigit()))?;
        bytes.push(u8::from_str_radix(digits, 16).ok()?);
        bytes.extend_from_slice(&part.as_bytes()[2..]);
    }
    String::from_utf8(bytes).ok()
}

/// Fills in `{expression}` parts of some text. Other braces can be given, and a
/// backslash before the opening one makes it plain text.
fn template(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let Some(source) = context.text(&arg(args, 1))? else { return Ok(Value::Undefined) };
    let braces = match optional(args, 2) {
        Some(Value::Array(braces)) => {
            let brace = |at| context.text(&braces.get(at).unwrap_or_default());
            [brace(0)?, brace(1)?].map(|brace| brace.and_then(|text| text.chars().next()))
        }
        _ => [Some('{'), Some('}')],
    };
    let [Some(open), Some(close)] = braces else { return Ok(Value::Undefined) };
    let fill = |part| match part {
        Part::Text(text) => Ok(Value::text(text)),
        Part::Expression(source) => {
            context.transform(args[0].clone(), &Value::text(format!("(: {source} :)")))
        }
    };
    let parts = context.collect(template_parts(&source, open, close).into_iter().map(fill))?;
    Ok(text_or_undefined(context.join(&parts, "")?))
}

enum Part {
    Text(String),
    Expression(String),
}

/// Splits a template into its parts. Braces inside an expression must balance.
fn template_parts(source: &str, open: char, close: char) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0;
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if depth == 0 && chars.peek() == Some(&open) => current.extend(chars.next()),
            _ if c == open && depth == 0 => {
                parts.push(Part::Text(std::mem::take(&mut current)));
                depth = 1;
            }
            _ if c == close && depth == 1 => {
                parts.push(Part::Expression(std::mem::take(&mut current)));
                depth = 0;
            }
            _ => {
                if depth > 0 {
                    depth += i32::from(c == open) - i32::from(c == close);
                }
                current.push(c);
            }
        }
    }
    if depth == 0 {
        parts.push(Part::Text(current));
    }
    parts
}
