//! Breaking long lines of YAML at spaces.
//!
//! This follows `foldFlowLines()` of the `yaml` package for Node.js (ISC
//! license, copyright Eemeli Aro) step by step, so that lines break in the same
//! places.

const WIDTH: usize = 80;
/// Text is never made narrower than this, however deep it is.
const MIN_WIDTH: usize = 20;

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    /// Plain or in single quotes.
    Flow,
    /// Below `>`.
    Block,
    /// In double quotes, where a line can break anywhere.
    Quoted,
}

/// Whether any line is too long to stay as it is.
pub fn too_long(text: &str, indent: &str) -> bool {
    text.split('\n').any(|line| line.chars().count() > WIDTH.saturating_sub(indent.len()))
}

/// Breaks lines, and says whether any is still too long. `start` is how much of
/// the first line is used already.
pub fn fold(text: &str, indent: &str, mode: Mode, start: Option<usize>) -> (String, bool) {
    let chars: Vec<char> = text.chars().collect();
    let step = (1 + MIN_WIDTH).max((1 + WIDTH).saturating_sub(indent.len()));
    if chars.len() <= step {
        return (text.to_string(), false);
    }
    // Block text starts on a line of its own, after the indent.
    let start = if mode == Mode::Block { Some(indent.len()) } else { start };
    let mut breaks: Vec<usize> = Vec::new();
    let mut escaped: Vec<usize> = Vec::new();
    let mut end = WIDTH.saturating_sub(indent.len());
    match start {
        Some(start) if start > WIDTH - MIN_WIDTH => breaks.push(0),
        Some(start) => end = WIDTH - start,
        None => {}
    }
    let is_space = |c: Option<&char>| matches!(c, Some(' ' | '\t'));
    let is_gap = |c: Option<&char>| matches!(c, None | Some(' ' | '\t' | '\n'));
    let mut place: Option<usize> = None;
    let mut before: Option<char> = None;
    let mut overflows = false;
    let (mut escape_start, mut escape_end) = (None, None);
    let mut at = 0;
    if mode == Mode::Block {
        at = skip_indented(&chars, 0, indent.len());
        if at > 0 {
            end = at - 1 + step;
        }
    }
    while at < chars.len() {
        let mut c = chars[at];
        if mode == Mode::Quoted && c == '\\' {
            escape_start = Some(at);
            at += if chars.get(at + 1) == Some(&'x') { 3 } else { 1 };
            escape_end = Some(at);
        }
        if c == '\n' {
            if mode == Mode::Block {
                at = skip_indented(&chars, at + 1, indent.len()) - 1;
            }
            end = at + indent.len() + step;
            place = None;
        } else {
            if c == ' ' && !is_gap(before.as_ref()) && !is_gap(chars.get(at + 1)) {
                place = Some(at);
            }
            if at >= end {
                if let Some(space) = place.take().filter(|space| *space > 0) {
                    breaks.push(space);
                    end = space + step;
                } else if mode == Mode::Quoted {
                    while is_space(before.as_ref()) && at + 1 < chars.len() {
                        before = Some(c);
                        at += 1;
                        c = chars[at];
                        overflows = true;
                    }
                    // Leave room for the backslash, and do not break an escape.
                    let after_escape = escape_end.is_none_or(|end| at > end + 1);
                    let cut = if after_escape { at - 2 } else { escape_start.unwrap_or(1) - 1 };
                    if escaped.contains(&cut) {
                        return (text.to_string(), overflows);
                    }
                    breaks.push(cut);
                    escaped.push(cut);
                    end = cut + step;
                } else {
                    overflows = true;
                }
            }
        }
        before = Some(c);
        at += 1;
    }
    (join(&chars, &breaks, &escaped, indent), overflows)
}

fn join(chars: &[char], breaks: &[usize], escaped: &[usize], indent: &str) -> String {
    let part = |from: usize, to: usize| chars[from.min(to)..to].iter().collect::<String>();
    let Some(first) = breaks.first() else { return part(0, chars.len()) };
    let mut out = part(0, *first);
    for (index, place) in breaks.iter().enumerate() {
        let end = breaks.get(index + 1).copied().unwrap_or(chars.len());
        if *place == 0 {
            out = format!("\n{indent}{}", part(0, end));
            continue;
        }
        if escaped.contains(place) {
            out.push(chars[*place]);
            out.push('\\');
        }
        out.push_str(&format!("\n{indent}{}", part(place + 1, end)));
    }
    out
}

/// Skips lines that start with more than the indent, which are never folded.
/// `line` is the start of a line, and so is the result.
fn skip_indented(chars: &[char], line: usize, indent: usize) -> usize {
    let mut start = line;
    let mut at = line;
    while matches!(chars.get(at), Some(' ' | '\t')) {
        if at < start + indent {
            at += 1;
            continue;
        }
        while at < chars.len() && chars[at] != '\n' {
            at += 1;
        }
        start = at + 1;
        at = start;
    }
    start.min(chars.len())
}
