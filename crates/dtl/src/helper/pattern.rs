//! Helpers that search text, for other text or for a regex.

use super::args::{arg, optional, text_or_undefined};
use super::Helper;
use crate::regex::{Captures, Compiled};
use crate::run::Context;
use crate::Error;
use dtl_values::{Kind, Value};
use std::sync::Arc;

pub fn helpers() -> Vec<Helper> {
    vec![
        Helper::new(&["replace"]).on(Kind::Text, replace),
        Helper::new(&["match"]).on(Kind::Text, find).on_any(|_, _| Ok(Value::from(vec![]))),
        Helper::new(&["split"])
            .on(Kind::Text, split)
            .on_each(&[Kind::Array, Kind::Undefined], |_, args| Ok(args[0].clone())),
        Helper::new(&["escape"]).on(Kind::Text, escape).on_any(|_, args| Ok(args[0].clone())),
    ]
}

fn replace(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let Some(text) = context.text(&args[0])? else { return Ok(Value::Undefined) };
    let Some(replacement) = context.join(&[arg(args, 2)], "")? else { return Ok(Value::Undefined) };
    let result = match context.search(&arg(args, 1))? {
        Some(Search::Text(search)) => text.replacen(&*search, &replacement, 1),
        Some(Search::Regex(found)) => {
            let fill =
                |captures: &Captures| fill_in(&replacement, captures, &text, found.has_names());
            replace_with(context, &found, &text, found.global, fill)?
        }
        None => return Ok(Value::Undefined),
    };
    Ok(Value::text(result))
}

/// Replaces the first match, or every match, with what `fill` makes of it.
fn replace_with(
    context: &Context,
    regex: &Compiled,
    text: &str,
    every: bool,
    fill: impl Fn(&Captures) -> String,
) -> Result<String, Error> {
    let (mut out, mut done, mut tally) = (String::new(), 0, context.run.tally_text());
    for captures in regex.matches(context.run, text).take(if every { usize::MAX } else { 1 }) {
        let captures = captures?;
        let (start, end) = captures.range();
        let filled = fill(&captures);
        tally.add((start - done).saturating_add(filled.len()))?;
        out.push_str(&text[done..start]);
        out.push_str(&filled);
        done = end;
    }
    Ok(out + &text[done..])
}

/// Fills in a replacement as JavaScript does: `$1` to `$99` and `$<name>` are
/// captures, `$&` is the whole match and `$$` is a dollar sign. A name means
/// something only if the regex has any.
fn fill_in(replacement: &str, captures: &Captures, text: &str, has_names: bool) -> String {
    let mut out = String::new();
    let mut rest = replacement;
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let (start, end) = captures.range();
        let (value, length) = match rest.chars().next() {
            Some('$') => ("$", 1),
            Some('&') => (&text[start..end], 1),
            Some('`') => (&text[..start], 1),
            Some('\'') => (&text[end..], 1),
            Some('<') if has_names => match rest[1..].split_once('>') {
                Some((name, _)) => (captures.name(name).unwrap_or_default(), name.len() + 2),
                None => ("$", 0),
            },
            _ => match capture_number(rest, captures.len()) {
                Some((number, digits)) => (captures.get(number).unwrap_or_default(), digits),
                None => ("$", 0),
            },
        };
        out.push_str(value);
        rest = &rest[length..];
    }
    out + rest
}

/// Reads a capture number of one or two digits, if there is such a capture.
fn capture_number(text: &str, count: usize) -> Option<(usize, usize)> {
    let digits = text.bytes().take(2).take_while(u8::is_ascii_digit).count();
    (1..=digits).rev().find_map(|length| {
        let number = text[..length].parse().ok()?;
        (1..count).contains(&number).then_some((number, length))
    })
}

/// The first match and its captures, or every match if the regex has `g`.
fn find(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let (Some(text), Some(search)) = (context.text(&args[0])?, context.search(&arg(args, 1))?)
    else {
        return Ok(Value::from(vec![]));
    };
    let found: Vec<Value> = match search {
        Search::Text(search) => {
            text.contains(&*search).then(|| Value::Text(search.clone())).into_iter().collect()
        }
        Search::Regex(regex) => {
            let mut matches = regex.matches(context.run, &text);
            if regex.global {
                context.collect(matches.map(|found| Ok(text_or_undefined(found?.get(0)))))?
            } else {
                let first = matches.next().transpose()?;
                first.map_or(Vec::new(), |found| found.iter().map(text_or_undefined).collect())
            }
        }
    };
    Ok(found.into())
}

fn split(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let Some(separator) = optional(args, 1) else {
        return Ok(Value::from(vec![args[0].clone()]));
    };
    let (Some(text), Some(separator)) = (context.text(&args[0])?, context.search(separator)?)
    else {
        return Ok(Value::Undefined);
    };
    Ok(separator.split(context, &text)?.into())
}

/// Puts a backslash before every `.`, or before each of the characters given.
/// These can also be given as a regex.
fn escape(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let Some(text) = context.text(&args[0])? else { return Ok(Value::Undefined) };
    let characters = match optional(args, 1) {
        None => ".".into(),
        Some(Value::Regex(regex)) => regex.pattern.as_str().into(),
        Some(characters) => context.text(characters)?.unwrap_or_default(),
    };
    if characters.starts_with(['(', '[']) && characters.len() > 1 {
        let Some(Search::Regex(special)) = context.pattern(&characters, "")? else {
            return Ok(Value::Undefined);
        };
        let escaped = replace_with(context, &special, &text, true, |found| {
            format!("\\{}", found.get(0).unwrap_or_default())
        })?;
        return Ok(Value::text(escaped));
    }
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if characters.contains(c) {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    Ok(Value::text(escaped))
}

// ---- What to search for ----

/// What to look for: some text, or a regex.
pub enum Search {
    Text(Arc<str>),
    Regex(Arc<Compiled>),
}

impl Context<'_> {
    /// Reads a search argument. Text written as `/pattern/flags`, or a list of
    /// a pattern and its flags, is a regex.
    /// Gives `None` if the value cannot be searched for.
    pub fn search(&self, value: &Value) -> Result<Option<Search>, Error> {
        if let Value::Regex(regex) = value {
            let compiled = self.run.engine.regex(&regex.pattern, &regex.flags)?;
            return Ok(Some(Search::Regex(compiled)));
        }
        if let Value::Array(parts) = value {
            let part = |at| self.text(&parts.get(at).unwrap_or_default());
            return match part(0)? {
                Some(pattern) => self.pattern(&pattern, &part(1)?.unwrap_or_default()),
                None => Ok(None),
            };
        }
        let Some(text) = self.text(value)? else { return Ok(None) };
        match written_as_regex(&text) {
            Some((pattern, flags)) => self.pattern(pattern, flags),
            None => Ok(Some(Search::Text(text))),
        }
    }

    pub fn pattern(&self, pattern: &str, flags: &str) -> Result<Option<Search>, Error> {
        match self.run.engine.regex(pattern, flags) {
            Ok(compiled) => Ok(Some(Search::Regex(compiled))),
            Err(Error::Regex { .. }) => Ok(None),
            Err(other) => Err(other),
        }
    }
}

fn written_as_regex(text: &str) -> Option<(&str, &str)> {
    let mark = text.chars().next().filter(|c| matches!(c, '/' | '#'))?;
    let (pattern, flags) = text[1..].rsplit_once(mark)?;
    flags.bytes().all(|flag| b"gimsuy".contains(&flag)).then_some((pattern, flags))
}

impl Search {
    /// Splits text wherever this is found. Empty text splits into characters.
    /// Captures in a regex are included between the pieces.
    pub fn split(&self, context: &Context, text: &str) -> Result<Vec<Value>, Error> {
        Ok(match self {
            Search::Text(separator) if separator.is_empty() => {
                context.collect(text.chars().map(|c| Ok(Value::text(c.to_string()))))?
            }
            Search::Text(separator) => {
                context.collect(text.split(&**separator).map(|piece| Ok(Value::text(piece))))?
            }
            Search::Regex(regex) => split_by_regex(context, regex, text)?,
        })
    }
}

fn split_by_regex(context: &Context, regex: &Compiled, text: &str) -> Result<Vec<Value>, Error> {
    if text.is_empty() && regex.is_match(context.run, text)? {
        return Ok(Vec::new());
    }
    let (mut pieces, mut done, mut tally) = (Vec::new(), 0, context.run.tally_items());
    for captures in regex.matches(context.run, text) {
        let captures = captures?;
        let (start, end) = captures.range();
        // An empty match divides nothing at either end of a piece.
        if end == done || start == text.len() {
            continue;
        }
        tally.add_values(captures.len())?;
        tally.add(end - done)?;
        pieces.push(Value::text(&text[done..start]));
        pieces.extend(captures.iter().skip(1).map(text_or_undefined));
        done = end;
    }
    pieces.push(Value::text(&text[done..]));
    Ok(pieces)
}
