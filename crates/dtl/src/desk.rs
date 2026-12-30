//! What a thread needs to run transforms, and how many threads can do so.
//!
//! Every thread that works has a desk, which remembers the expressions and regexes that it
//! has used. Threads do not share this. It would be correct, but slow: each use of a shared
//! value changes its counter of users, and the processors then wait for each other.
//!
//! The desks also count the threads. One that needs help with a long list can only get it
//! while fewer desks are taken than there may be threads. So the limit is for the engine as
//! a whole, for lists inside lists and for several runs at the same time.

use crate::regex::Compiled;
use crate::Error;
use dtl_syntax::{Expr, Uses};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Deref;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// An expression that is ready to run.
pub(crate) struct Parsed {
    pub tree: Expr,
    pub uses: Uses,
}

#[derive(Default)]
pub(crate) struct Desk {
    expressions: Cache<Parsed>,
    regexes: Cache<Compiled>,
}

impl Desk {
    pub fn parse(&self, source: &str) -> Result<Arc<Parsed>, Error> {
        self.expressions.get_or_make(source, || {
            let tree = dtl_syntax::parse(source)
                .map_err(|problem| Error::Parse { expression: source.to_string(), problem })?;
            let uses = Uses::of(&tree);
            Ok(Parsed { tree, uses })
        })
    }

    pub fn regex(&self, pattern: &str, flags: &str) -> Result<Arc<Compiled>, Error> {
        let key = format!("{flags}/{pattern}");
        self.regexes.get_or_make(&key, || Compiled::new(pattern, flags))
    }
}

/// Remembers results by the text they were made from.
struct Cache<T> {
    entries: RefCell<HashMap<String, Arc<T>>>,
}

/// Text built from data could otherwise fill memory. Starting again when full
/// is simple, and cheap because entries are quick to rebuild.
const MAX_ENTRIES: usize = 5_000;

impl<T> Default for Cache<T> {
    fn default() -> Self {
        Cache { entries: RefCell::default() }
    }
}

impl<T> Cache<T> {
    /// Returns the stored value for `key`, making it first if needed. Failures
    /// are not stored.
    fn get_or_make(
        &self,
        key: &str,
        make: impl FnOnce() -> Result<T, Error>,
    ) -> Result<Arc<T>, Error> {
        if let Some(value) = self.entries.borrow().get(key) {
            return Ok(value.clone());
        }
        let value = Arc::new(make()?);
        let mut entries = self.entries.borrow_mut();
        if entries.len() >= MAX_ENTRIES {
            entries.clear();
        }
        entries.insert(key.to_string(), value.clone());
        Ok(value)
    }
}

/// All the desks of an engine. There are never more than have been in use at one time.
#[derive(Default)]
pub(crate) struct Desks {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// The one that was used last comes first, because it is the most likely to know what
    /// the next run needs.
    free: Vec<Desk>,
    taken: usize,
}

impl Desks {
    /// For a thread that calls the engine. The host decides how many of those there are, so
    /// this always works.
    pub fn take(&self) -> TakenDesk<'_> {
        self.take_from(self.lock())
    }

    /// For a thread that would help, if fewer than `limit` are working.
    pub fn take_below(&self, limit: usize) -> Option<TakenDesk<'_>> {
        let state = self.lock();
        (state.taken < limit).then(|| self.take_from(state))
    }

    fn take_from(&self, mut state: MutexGuard<State>) -> TakenDesk<'_> {
        state.taken += 1;
        let desk = state.free.pop().unwrap_or_default();
        TakenDesk { desks: self, desk }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // Nothing that can fail happens while this is locked, so it is always in order.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A desk that is in use, until this is dropped.
pub(crate) struct TakenDesk<'d> {
    desks: &'d Desks,
    desk: Desk,
}

impl Deref for TakenDesk<'_> {
    type Target = Desk;

    fn deref(&self) -> &Desk {
        &self.desk
    }
}

impl Drop for TakenDesk<'_> {
    fn drop(&mut self) {
        let mut state = self.desks.lock();
        state.taken -= 1;
        state.free.push(std::mem::take(&mut self.desk));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helping_threads_are_limited_and_calling_threads_are_not() {
        let desks = Desks::default();
        let first = desks.take();
        assert!(desks.take_below(1).is_none());
        let second = desks.take_below(2).unwrap();
        assert!(desks.take_below(2).is_none());
        let third = desks.take();
        drop(second);
        assert!(desks.take_below(2).is_none());
        drop(third);
        assert!(desks.take_below(2).is_some());
        drop(first);
        assert_eq!(desks.lock().taken, 0);
        assert_eq!(desks.lock().free.len(), 3);
    }

    #[test]
    fn the_next_run_gets_the_desk_of_the_last() {
        let desks = Desks::default();
        let parsed = desks.take().parse("1 + 1").unwrap();
        assert!(Arc::ptr_eq(&parsed, &desks.take().parse("1 + 1").unwrap()));
    }
}
