//! The line editor: Tab, hints, and lines that go on.

use super::complete::{choices, takes_file};
use super::place::open_calls;
use super::Session;
use rustyline::completion::{Completer, FilenameCompleter, Pair};
use rustyline::highlight::Highlighter;
use rustyline::hint::{Hint, Hinter};
use rustyline::validate::{ValidationContext, ValidationResult, Validator};
use rustyline::{Context, Helper, Result};
use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;

/// The longest hint to show. A longer one could wrap onto the next line.
const MAX_HINT: usize = 60;

pub struct Assistant {
    pub session: Rc<RefCell<Session>>,
    pub files: FilenameCompleter,
    pub color: bool,
}

impl Helper for Assistant {}

impl Completer for Assistant {
    type Candidate = Pair;

    fn complete(&self, line: &str, pos: usize, context: &Context) -> Result<(usize, Vec<Pair>)> {
        if takes_file(line) {
            return self.files.complete(line, pos, context);
        }
        let found = choices(&self.session.borrow(), &line[..pos]);
        let pair = |word: String| Pair { display: word.clone(), replacement: word };
        Ok((found.start, found.words.into_iter().map(pair).collect()))
    }
}

/// Shown after the cursor, and never typed for the person.
pub struct Reminder(String);

impl Hint for Reminder {
    fn display(&self) -> &str {
        &self.0
    }

    fn completion(&self) -> Option<&str> {
        None
    }
}

impl Hinter for Assistant {
    type Hint = Reminder;

    /// Shows how to call the helper that is being typed.
    fn hint(&self, line: &str, pos: usize, _: &Context) -> Option<Reminder> {
        if pos < line.len() || line.starts_with('.') {
            return None;
        }
        syntax_hint(&self.session.borrow(), line).map(Reminder)
    }
}

fn syntax_hint(session: &Session, line: &str) -> Option<String> {
    let mut calls = open_calls(line).into_iter().rev();
    let helper = calls.find_map(|(name, _)| session.engine.helper(name))?;
    let syntax: String = helper.syntax.chars().take(MAX_HINT).collect();
    Some(format!("    {syntax}"))
}

impl Highlighter for Assistant {
    fn highlight_hint<'h>(&self, hint: &'h str) -> Cow<'h, str> {
        if self.color {
            format!("\x1b[90m{hint}\x1b[0m").into()
        } else {
            hint.into()
        }
    }

    fn highlight_prompt<'b, 's: 'b, 'p: 'b>(&'s self, prompt: &'p str, _: bool) -> Cow<'b, str> {
        if self.color {
            "\x1b[32mDTL\x1b[34m>\x1b[0m ".into()
        } else {
            prompt.into()
        }
    }
}

impl Validator for Assistant {
    fn validate(&self, context: &mut ValidationContext) -> Result<ValidationResult> {
        Ok(if is_unfinished(context.input()) {
            ValidationResult::Incomplete
        } else {
            ValidationResult::Valid(None)
        })
    }
}

/// Whether to wait for another line: a bracket or quote is still open. An empty
/// line ends the wait, so nobody gets stuck.
pub fn is_unfinished(input: &str) -> bool {
    if input.starts_with('.') || input.ends_with('\n') {
        return false;
    }
    let mut open = 0;
    let mut quote = None;
    let mut chars = input.chars();
    while let Some(c) = chars.next() {
        match (c, quote) {
            ('\\', _) => {
                chars.next();
            }
            (c, Some(mark)) if c == mark => quote = None,
            (_, Some(_)) => {}
            ('\'' | '"' | '`', None) => quote = Some(c),
            ('(' | '[' | '{', None) => open += 1,
            (')' | ']' | '}', None) => open -= 1,
            _ => {}
        }
    }
    open > 0 || quote.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_brackets_and_quotes_to_close() {
        for unfinished in ["(1 + 2", "map($a '(: $item", "{\"out\": 1,", "'it\\'s"] {
            assert!(is_unfinished(unfinished), "{unfinished}");
        }
        for finished in ["1 +", "(1 + 2)", "'(('", "", ")", ".help (", "(1 +\n"] {
            assert!(!is_unfinished(finished), "{finished}");
        }
    }

    #[test]
    fn reminds_how_to_call_the_innermost_helper() {
        let session = Session::default();
        let hint = |line| syntax_hint(&session, line).unwrap_or_default();
        assert!(hint("map($a '(: lc(").contains("lc("));
        assert!(hint("map($a '(: lc($item) ").contains("map("));
        assert_eq!(hint("(1 + 2"), "");
        assert_eq!(hint("map($a)"), "");
    }
}
