//! Choosing how to write text in YAML: plain, quoted, or as a block of lines.

use super::fold::{fold, too_long, Mode};
use crate::input::is_yaml_word;

/// Where some text will go.
pub struct Place<'a> {
    /// What every line after the first starts with.
    pub indent: &'a str,
    /// How much is on the first line already, if that is known.
    pub start: Option<usize>,
    pub is_key: bool,
}

pub fn scalar(text: &str, place: &Place) -> String {
    let is_control = |c: char| c.is_control() && c != '\t' && c != '\n';
    if text.contains(is_control) {
        return double_quoted(text, place);
    }
    if place.is_key && text.contains('\n') {
        return quoted(text, place);
    }
    if !can_be_plain(text) {
        return if place.is_key || !text.contains('\n') {
            quoted(text, place)
        } else {
            block(text, place)
        };
    }
    if text.contains('\n') {
        return block(text, place);
    }
    if has_document_marker(text) {
        match place.indent {
            "" => return block(text, place),
            super::STEP if place.is_key => return quoted(text, place),
            _ => {}
        }
    }
    if is_yaml_word(text) {
        return quoted(text, place);
    }
    if place.is_key {
        text.to_string()
    } else {
        fold(text, place.indent, Mode::Flow, place.start).0
    }
}

/// Whether YAML would read this as something other than text, or as the start of
/// something.
fn can_be_plain(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let Some(first) = chars.first() else { return true };
    let is_space = |c: char| c == ' ' || c == '\t';
    let bad_start = "\n\t ,[]{}#&*!|>'\"%@`".contains(*first)
        || ("?-".contains(*first) && chars.get(1).is_none_or(|second| is_space(*second)));
    let bad_pair = |pair: &[char]| {
        ("\n:".contains(pair[0]) && is_space(pair[1]))
            || (is_space(pair[0]) && pair[1] == '\n')
            || ("\n\t ".contains(pair[0]) && pair[1] == '#')
    };
    !bad_start && !chars.windows(2).any(bad_pair) && !text.ends_with(['\n', '\t', ' ', ':'])
}

/// Whether a line looks like the start or end of a document.
fn has_document_marker(text: &str) -> bool {
    text.split('\n').any(|line| ["%", "---", "..."].iter().any(|mark| line.starts_with(mark)))
}

fn quoted(text: &str, place: &Place) -> String {
    if text.contains('"') && !text.contains('\'') {
        single_quoted(text, place)
    } else {
        double_quoted(text, place)
    }
}

/// The indent, or one for text that must have some.
fn needed_indent<'a>(text: &str, place: &Place<'a>) -> &'a str {
    if place.indent.is_empty() && has_document_marker(text) {
        super::STEP
    } else {
        place.indent
    }
}

fn single_quoted(text: &str, place: &Place) -> String {
    let near_space = [" \n", "\t\n", "\n ", "\n\t"].iter().any(|pair| text.contains(pair));
    if near_space || (place.is_key && text.contains('\n')) {
        return double_quoted(text, place);
    }
    let indent = needed_indent(text, place);
    let inside = after_newlines(&text.replace('\'', "''"), &format!("\n{indent}"));
    let result = format!("'{inside}'");
    if place.is_key {
        result
    } else {
        fold(&result, indent, Mode::Flow, place.start).0
    }
}

/// The shortest text for which a line break is written as one.
const MIN_MULTI_LINE: usize = 40;

fn double_quoted(text: &str, place: &Place) -> String {
    let indent = needed_indent(text, place);
    let chars: Vec<char> = text.chars().collect();
    let json_length = serde_json::Value::from(text).to_string().chars().count();
    let breaks_lines = !place.is_key && json_length >= MIN_MULTI_LINE;
    let mut out = String::from("\"");
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        match c {
            '\n' if breaks_lines && at + 1 < chars.len() => {
                // Folding will remove the first of these.
                out.push_str("\n\n");
                while chars.get(at + 1) == Some(&'\n') && at + 2 < chars.len() {
                    out.push('\n');
                    at += 1;
                }
                out.push_str(indent);
                if chars.get(at + 1) == Some(&' ') {
                    out.push('\\');
                }
            }
            ' ' if chars.get(at + 1) == Some(&'\n') => out.push_str("\\ "),
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\0' => out.push_str("\\0"),
            '\u{7}' => out.push_str("\\a"),
            '\u{b}' => out.push_str("\\v"),
            '\u{1b}' => out.push_str("\\e"),
            c if u32::from(c) < 0x20 => out.push_str(&format!("\\x{:02x}", u32::from(c))),
            c => out.push(c),
        }
        at += 1;
    }
    out.push('"');
    if place.is_key {
        out
    } else {
        fold(&out, indent, Mode::Quoted, place.start).0
    }
}

// ---- Blocks of lines ----

/// Writes text as lines below `|`, or below `>` if long lines are folded.
fn block(text: &str, place: &Place) -> String {
    let is_blank = |c: char| c == '\n' || c == '\t' || c == ' ';
    let last_line = text.rsplit_once('\n').map(|(_, last)| last);
    if last_line.is_some_and(|last| !last.is_empty() && last.chars().all(is_blank)) {
        return quoted(text, place);
    }
    let indent = needed_indent(text, place);
    let body = text.trim_end_matches(is_blank);
    let end = &text[body.len()..];
    // Says what to do with line breaks at the end: drop, keep all, or keep one.
    let ending = match end.find('\n') {
        None => "-",
        Some(at) if body.is_empty() || at + 1 != end.len() => "+",
        Some(_) => "",
    };
    let end = end.strip_suffix('\n').unwrap_or(end);
    let end = match end.trim_end_matches('\n') {
        "" => end.to_string(),
        spaces => after_newlines(spaces, indent) + &end[spaces.len()..],
    };
    let spaces = &body[..body.len() - body.trim_start_matches([' ', '\n']).len()];
    let start = spaces.rfind('\n').map_or("", |at| &spaces[..=at]);
    let lines = &body[start.len()..];
    let start = after_newlines(start, indent);
    let size = match (spaces.contains(' '), indent) {
        (false, _) => "",
        (true, "") => "1",
        (true, _) => "2",
    };
    if too_long(text, indent) {
        let folded = after_newlines(&unfold(lines), indent);
        let (folded, overflows) = fold(&format!("{start}{folded}{end}"), indent, Mode::Block, None);
        if !overflows {
            return format!(">{size}{ending}\n{indent}{folded}");
        }
    }
    format!("|{size}{ending}\n{indent}{start}{}{end}", after_newlines(lines, indent))
}

/// Doubles line breaks, because folding turns one into a space. Lines that start
/// with a space are never folded, so the breaks around them stay single.
fn unfold(text: &str) -> String {
    let is_space = |c: Option<&char>| matches!(c, Some(' ' | '\t'));
    let is_blank = |c: Option<&char>| matches!(c, Some(' ' | '\t' | '\n'));
    let mut doubled = Vec::new();
    for c in text.chars() {
        if c == '\n' && doubled.last() != Some(&'\n') {
            doubled.push('\n');
        }
        doubled.push(c);
    }
    let mut out = String::new();
    let mut at = 0;
    while at < doubled.len() {
        let line = if at == 0 && is_space(doubled.first()) { 0 } else { at + 1 };
        if !(line == 0 || doubled[at] == '\n' && is_space(doubled.get(line))) {
            out.push(doubled[at]);
            at += 1;
            continue;
        }
        at = line;
        while at < doubled.len() && doubled[at] != '\n' {
            out.push(doubled[at]);
            at += 1;
        }
        let blank = (at..).take_while(|at| is_blank(doubled.get(*at))).count();
        if blank > 0 && doubled[at + blank - 1] == '\n' {
            out.extend(&doubled[at..at + blank - 1]);
            at += blank;
        }
    }
    out
}

/// Adds something after every run of line breaks.
fn after_newlines(text: &str, added: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        if c == '\n' && chars.peek() != Some(&'\n') {
            out.push_str(added);
        }
    }
    out
}
