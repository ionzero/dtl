//! Working out where in an expression the cursor is, and what data it can see.

use super::Session;
use dtl::Value;

/// Helpers whose transforms see each item as `$item`.
const PER_ITEM: [&str; 5] = ["map", "grep", "first", "group", "reduce"];
/// Helpers whose transforms see each item as `$.`.
const PER_INPUT: [&str; 2] = ["sort_by", "remap"];

/// Finds the start of the path or name at the end of a line.
pub fn word_start(line: &str) -> usize {
    let mut start = line.len();
    let mut chars = line.char_indices().rev().peekable();
    while let Some((at, c)) = chars.next() {
        match c {
            '$' | '@' => return at,
            // Step over `[0]` or `['a key']`.
            ']' => {
                for (at, c) in chars.by_ref() {
                    start = at;
                    if c == '[' {
                        break;
                    }
                }
            }
            c if c.is_alphanumeric() || "_.-".contains(c) => start = at,
            _ => break,
        }
    }
    // A sign is not part of a name.
    start + line[start..].len() - line[start..].trim_start_matches(['-', '.']).len()
}

/// The data that a path at the end of `before` can see. Inside the transform of
/// `map()` and others, this has the first item of their list as an example.
pub fn visible(session: &Session, before: &str) -> Value {
    for (name, arguments) in open_calls(before).into_iter().rev() {
        let list = first_argument(arguments);
        // It is still being typed, so this is not inside the transform yet.
        if list.len() == arguments.trim_start().len() {
            continue;
        }
        let list = session.peek(&session.input, list);
        let (key, item) = match &list {
            Value::Array(items) => (Value::from(0), items.get(0)),
            Value::Object(fields) => match fields.entry(0) {
                Some((key, value)) => (Value::Text(key), Some(value)),
                None => (Value::Undefined, None),
            },
            _ => continue,
        };
        let Some(item) = item else { continue };
        if PER_INPUT.contains(&name) {
            return item;
        }
        if PER_ITEM.contains(&name) {
            let names = [("item", item), ("index", key), ("all", list.clone())];
            let names = names.map(|(name, value)| (name.into(), value));
            return Value::Object(names.into_iter().collect());
        }
    }
    session.input.clone()
}

/// The calls that are not closed yet, from the outside in, each with the text
/// after its bracket. Quotes are ignored, because transforms are inside them.
pub fn open_calls(line: &str) -> Vec<(&str, &str)> {
    let mut open = Vec::new();
    for (at, c) in line.char_indices() {
        match c {
            '(' => {
                let before = &line[..at];
                let is_name = |c: char| c.is_alphanumeric() || "_.#&?^".contains(c);
                let name = before.len() - before.trim_end_matches(is_name).len();
                open.push((&before[at - name..], &line[at + 1..]));
            }
            ')' => {
                open.pop();
            }
            _ => {}
        }
    }
    open
}

/// The text up to the first space or comma that is not inside brackets.
fn first_argument(arguments: &str) -> &str {
    let arguments = arguments.trim_start();
    let mut depth = 0;
    let end = arguments.find(|c| {
        depth += i32::from("([{".contains(c)) - i32::from(")]}".contains(c));
        depth == 0 && (c == ' ' || c == ',')
    });
    &arguments[..end.unwrap_or(arguments.len())]
}
