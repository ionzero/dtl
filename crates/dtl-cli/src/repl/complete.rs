//! Finding what the Tab key can offer: fields of the data, helpers, commands,
//! topics and files.

use super::commands::COMMANDS;
use super::place::{visible, word_start};
use super::topics::TOPICS;
use super::Session;
use dtl::Value;

/// Positions of a list to offer.
const MAX_POSITIONS: usize = 5;

pub struct Choices {
    /// Where the word that is being typed starts.
    pub start: usize,
    pub words: Vec<String>,
}

pub fn choices(session: &Session, line: &str) -> Choices {
    if let Some(command) = line.strip_prefix('.') {
        if let Some((name, argument)) = command.split_once(' ') {
            return for_argument(session, line, name, argument);
        }
        let commands = COMMANDS.iter().map(|command| format!(".{}", command.name));
        return Choices { start: 0, words: starting_with(line, commands) };
    }
    let start = word_start(line);
    let word = &line[start..];
    let words = if word.starts_with('$') {
        fields(session, line, start)
    } else if word.starts_with('@') {
        starting_with(word, ["@index", "@all", "@timezone"].map(String::from).into_iter())
    } else if word.is_empty() {
        Vec::new()
    } else {
        let names = session.engine.helper_names().into_iter().map(|name| format!("{name}("));
        starting_with(word, names)
    };
    Choices { start, words }
}

fn starting_with(start: &str, words: impl Iterator<Item = String>) -> Vec<String> {
    words.filter(|word| word.starts_with(start)).collect()
}

fn for_argument(session: &Session, line: &str, name: &str, argument: &str) -> Choices {
    let start = line.len() - argument.len();
    match name {
        "help" => {
            let topics = TOPICS.iter().map(|topic| topic.name.to_string());
            let helpers = session.engine.helper_names().into_iter().map(String::from);
            Choices { start, words: starting_with(argument, topics.chain(helpers)) }
        }
        "use" | "shape" => {
            let inner = choices(session, argument);
            Choices { start: start + inner.start, words: inner.words }
        }
        // The editor completes the names of files by itself.
        _ => Choices { start, words: Vec::new() },
    }
}

pub fn takes_file(line: &str) -> bool {
    [".load ", ".loada ", ".save ", ".import "].iter().any(|command| line.starts_with(command))
}

/// Offers what comes next in a path such as `$people.0.na`.
fn fields(session: &Session, line: &str, start: usize) -> Vec<String> {
    let word = &line[start..];
    let (parent, partial) = match word.rsplit_once('.') {
        Some(("$", partial)) => ("$", partial),
        Some((parent, partial)) => (parent, partial),
        None => ("$", &word[1..]),
    };
    let root = visible(session, &line[..start]);
    let whole = if parent == "$" { "$." } else { parent };
    let keys: Vec<(String, Value)> = match session.peek(&root, whole) {
        Value::Object(fields) => {
            fields.iter().map(|(key, value)| (key.to_string(), value)).collect()
        }
        Value::Array(items) => items
            .iter()
            .take(MAX_POSITIONS)
            .enumerate()
            .map(|(at, item)| (at.to_string(), item))
            .collect(),
        _ => return Vec::new(),
    };
    let is_inside = |value: &Value| match value {
        Value::Object(fields) => !fields.is_empty(),
        Value::Array(items) => !items.is_empty(),
        _ => false,
    };
    let typed_dollar_dot = parent == "$" && word.starts_with("$.");
    let matching: Vec<_> = keys.into_iter().filter(|(key, _)| key.starts_with(partial)).collect();
    let only_one = matching.len() == 1;
    let offer = |(key, value): (String, Value)| {
        let path = step_to(if typed_dollar_dot { "$." } else { parent }, &key);
        // A dot shows that there is more inside.
        if only_one && is_inside(&value) {
            path + "."
        } else {
            path
        }
    };
    matching.into_iter().map(offer).collect()
}

/// The path to a field of what is at `parent`.
pub fn step_to(parent: &str, key: &str) -> String {
    let is_plain = !key.is_empty() && key.chars().all(|c| c.is_alphanumeric() || c == '_');
    match (is_plain, parent) {
        (true, "$" | "$.") => format!("{parent}{key}"),
        (true, _) => format!("{parent}.{key}"),
        (false, _) => {
            let mark = if key.contains('\'') { '`' } else { '\'' };
            format!("{}[{mark}{key}{mark}]", if parent == "$" { "$." } else { parent })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offers(line: &str) -> Vec<String> {
        let data = r#"{"people": [{"name": "Ann", "pet": {"kind": "cat"}, "odd key": 1}],
            "total": 3, "a.b": {"c": 1}}"#;
        let input = crate::input::json(data, true).unwrap();
        let session = Session { input, ..Session::default() };
        let found = choices(&session, line);
        found.words.iter().map(|word| format!("{}{word}", &line[..found.start])).collect()
    }

    #[test]
    fn offers_fields_of_the_data() {
        assert_eq!(offers("$to"), ["$total"]);
        assert_eq!(offers("1 + $to"), ["1 + $total"]);
        assert_eq!(offers("$."), ["$.people", "$.total", "$.['a.b']"]);
        assert_eq!(offers("$pe"), ["$people."]);
        assert_eq!(offers("$people."), ["$people.0."]);
        assert_eq!(offers("$people[0].pet."), ["$people[0].pet.kind"]);
        assert_eq!(offers("length($people.0.o"), ["length($people.0['odd key']"]);
        assert!(offers("$nothing.").is_empty());
    }

    #[test]
    fn knows_what_item_is_inside_a_transform() {
        assert_eq!(offers("map($people '(: $item.na"), ["map($people '(: $item.name"]);
        assert_eq!(offers("map($people '(: uc($item.pet."), ["map($people '(: uc($item.pet.kind"]);
        assert_eq!(offers("sort_by($people '(: $na"), ["sort_by($people '(: $name"]);
        assert_eq!(offers("map($peo"), ["map($people."]);
        assert!(offers("$item.na").is_empty());
    }

    #[test]
    fn offers_helpers_commands_and_topics() {
        assert_eq!(offers("sort"), ["sort(", "sort_by("]);
        assert_eq!(offers("1 -abs"), [] as [&str; 0]);
        assert_eq!(offers("1 -unf"), ["1 -unflatten("]);
        assert_eq!(offers(".he"), [".helpers", ".help"]);
        assert_eq!(offers(".help pat"), [".help paths"]);
        assert_eq!(offers(".use $to"), [".use $total"]);
        assert!(offers("").is_empty());
    }
}
