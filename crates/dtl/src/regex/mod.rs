//! Regular expressions. These are PCRE2's, with a limit on how long one match
//! may take.

mod pcre;

use crate::run::Run;
use crate::Error;
use pcre::{Pattern, Positions, Searcher, Start, Stop};
use pcre2_sys::{PCRE2_ANCHORED, PCRE2_CASELESS, PCRE2_DOTALL, PCRE2_MULTILINE};
use std::time::Instant;

/// A regex ready to run.
#[derive(Debug)]
pub struct Compiled {
    pattern: Pattern,
    source: String,
    /// Whether the `g` flag asks for every match, not only the first.
    pub global: bool,
}

/// One match: the text it covers, and what it captured.
pub struct Captures<'t> {
    text: &'t str,
    positions: Positions,
    names: &'t [(String, usize)],
}

impl Compiled {
    pub fn new(source: &str, flags: &str) -> Result<Self, Error> {
        let fail = |problem| Error::Regex { pattern: source.to_string(), problem };
        let mut options = 0;
        for flag in flags.chars() {
            options |= match flag {
                'i' => PCRE2_CASELESS,
                'm' => PCRE2_MULTILINE,
                's' => PCRE2_DOTALL,
                'y' => PCRE2_ANCHORED,
                // Patterns are always Unicode.
                'g' | 'u' => 0,
                other => return Err(fail(format!("unknown flag {other}"))),
            };
        }
        let pattern = Pattern::new(source, options).map_err(fail)?;
        Ok(Compiled { pattern, source: source.to_string(), global: flags.contains('g') })
    }

    pub fn has_names(&self) -> bool {
        !self.pattern.names.is_empty()
    }

    pub(crate) fn is_match(&self, run: &Run, text: &str) -> Result<bool, Error> {
        Ok(self.matches(run, text).next().transpose()?.is_some())
    }

    /// Every match in turn, as Perl and PCRE2 find them: an empty match can
    /// directly follow another match, but not another empty one. After an error
    /// there are no more.
    pub(crate) fn matches<'t>(
        &'t self,
        run: &'t Run,
        text: &'t str,
    ) -> impl Iterator<Item = Result<Captures<'t>, Error>> {
        let searcher = Searcher::new(&self.pattern, text);
        let mut next = Some(Start { at: 0, may_be_empty: true });
        std::iter::from_fn(move || {
            let found = self.search(run, &searcher, next.take()?).transpose()?;
            Some(found.map(|positions| {
                let captures = Captures { text, positions, names: &self.pattern.names };
                let (start, end) = captures.range();
                next = Some(Start { at: end, may_be_empty: start < end });
                captures
            }))
        })
    }

    fn search(
        &self,
        run: &Run,
        searcher: &Searcher,
        from: Start,
    ) -> Result<Option<Positions>, Error> {
        run.check_running()?;
        let limit = run.settings.regex_time_limit;
        let own = limit.and_then(|limit| Instant::now().checked_add(limit));
        let deadline = own.into_iter().chain(run.deadline).min();
        searcher.find(from, deadline).map_err(|stop| match (stop, limit) {
            (Stop::Other(problem), _) => {
                Error::RegexFailed { pattern: self.source.clone(), problem }
            }
            (Stop::Time, limit) => match (run.check_running(), limit) {
                (Ok(()), Some(limit)) => {
                    Error::RegexTimeLimit { pattern: self.source.clone(), limit }
                }
                _ => run.out_of_time(),
            },
        })
    }
}

impl<'t> Captures<'t> {
    /// Where the whole match starts and ends.
    pub fn range(&self) -> (usize, usize) {
        self.positions[0].unwrap_or_default()
    }

    /// The whole match at 0, or a capture. `None` if it took no part.
    pub fn get(&self, number: usize) -> Option<&'t str> {
        let (start, end) = (*self.positions.get(number)?)?;
        self.text.get(start..end)
    }

    /// The capture with this name. Several can share one; the first that took
    /// part is used.
    pub fn name(&self, name: &str) -> Option<&'t str> {
        let named = self.names.iter().filter(|(known, _)| known == name);
        named.filter_map(|(_, number)| self.get(*number)).next()
    }

    /// The whole match, then every capture.
    pub fn iter(&self) -> impl Iterator<Item = Option<&'t str>> + '_ {
        (0..self.len()).map(|number| self.get(number))
    }

    pub fn len(&self) -> usize {
        self.positions.len()
    }
}
