//! Doing the same work for each item of a list, on several threads if the host allows it.
//!
//! The list is divided into batches. The thread that has the list takes the next batch that
//! nobody has, does it, and repeats that. If the engine has threads to spare, others come to
//! do the same, and leave when there are no more batches. Then the first thread waits for
//! what the others still have in hand.
//!
//! Lists inside lists need nothing special. A thread that comes to help can ask for help
//! itself, and [`crate::desk`] makes sure that there are never too many.
//!
//! Whatever the threads do, the result is that of one thread: results are received in the
//! order of the list, and of all mistakes the first in the list is the one that counts.

use crate::desk::Desk;
use crate::run::{Context, Internal, Run, Scope};
use crate::{Engine, Error, Options, Settings};
use dtl_values::host::Source;
use dtl_values::Value;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::thread::{self, Scope as Threads};
use std::time::Instant;

/// As much as the main thread of a program usually has. Transforms inside transforms, up to
/// the limit on depth, need far less.
const STACK_SIZE: usize = 8 << 20;

/// WebAssembly has no threads. Knowing this when it is compiled leaves out all of the code
/// for them.
const HAS_THREADS: bool = cfg!(not(target_family = "wasm"));

/// What came of some items: the results up to the first mistake, and the mistake.
struct Batch<Made> {
    made: Vec<Made>,
    mistake: Option<Error>,
}

/// Which batches are still to do.
struct Batches {
    next: AtomicUsize,
    /// How many there are. After a mistake this is less, because those that come after it do
    /// not matter any more.
    end: AtomicUsize,
}

impl Batches {
    /// Whoever gets a batch must do it, because nobody else will. So this looks at the end
    /// first, and takes the batch after that. The other way around, a batch could be taken
    /// and then left, if the end changes in between.
    fn take(&self) -> Option<usize> {
        let next_after = |next| (next < self.end.load(Relaxed)).then_some(next + 1);
        self.next.try_update(Relaxed, Relaxed, next_after).ok()
    }

    /// How many threads could still be useful.
    fn left(&self) -> usize {
        self.end.load(Relaxed).saturating_sub(self.next.load(Relaxed))
    }

    fn end_after(&self, batch: usize) {
        self.end.fetch_min(batch + 1, Relaxed);
    }
}

/// What a thread gets of a run that another thread started. Unlike a [`Run`], several
/// threads can look at it.
struct Shared<'r> {
    engine: &'r Engine,
    options: &'r Options<'r>,
    settings: Settings,
    input_size: usize,
    source: Option<Arc<Source>>,
    depth: usize,
    deadline: Option<Instant>,
    scope: &'r Scope,
}

impl Shared<'_> {
    /// Calls `work` with a context for the thread that this is on.
    fn with_context(&self, desk: &Desk, work: impl FnOnce(&Context)) {
        let run = Run {
            engine: self.engine,
            desk,
            options: self.options,
            settings: self.settings,
            input_size: self.input_size,
            source: self.source.clone(),
            depth: Cell::new(self.depth),
            deadline: self.deadline,
        };
        let scope = Scope {
            input: self.scope.input.clone(),
            internal: Internal::new(),
            transforms: own_copy(&self.scope.transforms),
        };
        work(&Context { run: &run, scope: &scope, given: 0 });
    }
}

/// The same object with a counter of users of its own. Every item uses the transforms, so
/// threads that shared the counter would wait for each other all the time.
fn own_copy(transforms: &Value) -> Value {
    match transforms {
        Value::Object(named) => Value::Object(named.iter().collect()),
        other => other.clone(),
    }
}

impl<'r> Context<'r> {
    /// Does something for each number below `count`, and gives what comes of it to
    /// `receive`, in order. The first mistake of either ends it.
    ///
    /// Each thread first calls `prepare`, and gives what that made to `work` every time. So
    /// `prepare` is for what one thread can use again, but should not share.
    pub(crate) fn for_each<Prepared, Made: Send>(
        &self,
        count: usize,
        prepare: impl Fn() -> Prepared + Sync,
        work: impl Fn(&Context, &Prepared, usize) -> Result<Made, Error> + Sync,
        mut receive: impl FnMut(Made) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let Settings { threads, batch_size, .. } = self.run.settings;
        let size = batch_size.max(1);
        if !HAS_THREADS || threads <= 1 || count <= size {
            let prepared = prepare();
            for number in 0..count {
                self.run.check_running()?;
                receive(work(self, &prepared, number)?)?;
            }
            return Ok(());
        }

        let total = count.div_ceil(size);
        let batches = Batches { next: AtomicUsize::new(0), end: AtomicUsize::new(total) };
        let do_batch = |context: &Context, prepared: &Prepared, batch: usize| {
            let mut done = Batch { made: Vec::with_capacity(size), mistake: None };
            for number in batch * size..count.min((batch + 1) * size) {
                let result = context.run.check_running();
                match result.and_then(|()| work(context, prepared, number)) {
                    Ok(made) => done.made.push(made),
                    Err(mistake) => {
                        batches.end_after(batch);
                        done.mistake = Some(mistake);
                        break;
                    }
                }
            }
            done
        };
        // For a thread that comes to help.
        let shared = Shared {
            engine: self.run.engine,
            options: self.run.options,
            settings: self.run.settings,
            input_size: self.run.input_size(),
            source: self.run.source.clone(),
            depth: self.run.depth.get(),
            deadline: self.run.deadline,
            scope: self.scope,
        };
        let help = |desk: &Desk, results: Sender<(usize, Batch<Made>)>| {
            shared.with_context(desk, |context| {
                let prepared = prepare();
                while let Some(batch) = batches.take() {
                    let done = do_batch(context, &prepared, batch);
                    if results.send((batch, done)).is_err() {
                        return;
                    }
                }
            });
        };

        thread::scope(|threads_here| {
            let (sender, results) = channel();
            let mut in_order = InOrder { next: 0, early: BTreeMap::new(), receive: &mut receive };
            let mut outcome = Ok(());
            let prepared = prepare();
            loop {
                // Threads can become free at any time, so this asks again and again.
                while batches.left() > 1 && self.get_help(threads_here, &help, &sender, threads) {}
                let Some(batch) = batches.take() else { break };
                let done = do_batch(self, &prepared, batch);
                let others = results.try_iter();
                outcome = std::iter::once((batch, done))
                    .chain(others)
                    .try_for_each(|(batch, done)| in_order.add(batch, done));
                if outcome.is_err() {
                    break;
                }
            }
            if outcome.is_err() {
                // Nobody has to start anything more. This must not happen if all is well: a
                // thread that has just taken the last batch would leave it.
                batches.end.store(0, Relaxed);
            }
            // When the others are gone too, there are no more results.
            drop(sender);
            for (batch, done) in results {
                if outcome.is_ok() {
                    outcome = in_order.add(batch, done);
                }
            }
            if outcome.is_ok() {
                // A part of the result that is missing must never go unnoticed.
                assert_eq!(in_order.next, total, "a thread stopped before it was done");
            }
            outcome
        })
    }

    /// Starts a thread, if there may be one more.
    fn get_help<'s, Made: Send + 's>(
        &self,
        threads_here: &'s Threads<'s, '_>,
        help: &'s (impl Fn(&Desk, Sender<Made>) + Sync),
        sender: &Sender<Made>,
        limit: usize,
    ) -> bool
    where
        'r: 's,
    {
        let Some(desk) = self.run.engine.desks.take_below(limit) else { return false };
        let sender = sender.clone();
        let builder = thread::Builder::new().stack_size(STACK_SIZE);
        // If the system has no thread to give, the work goes on without it.
        builder.spawn_scoped(threads_here, move || help(&desk, sender)).is_ok()
    }
}

/// Receives batches in any order, and passes their results on in the order of the list.
struct InOrder<'f, Made, Receive> {
    /// The batch whose turn it is.
    next: usize,
    /// Batches whose turn has not come.
    early: BTreeMap<usize, Batch<Made>>,
    receive: &'f mut Receive,
}

impl<Made, Receive: FnMut(Made) -> Result<(), Error>> InOrder<'_, Made, Receive> {
    fn add(&mut self, batch: usize, done: Batch<Made>) -> Result<(), Error> {
        self.early.insert(batch, done);
        while let Some(done) = self.early.remove(&self.next) {
            self.next += 1;
            done.made.into_iter().try_for_each(&mut self.receive)?;
            if let Some(mistake) = done.mistake {
                return Err(mistake);
            }
        }
        Ok(())
    }
}
