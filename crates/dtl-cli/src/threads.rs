//! Doing work on several threads, with the results in the order of the input.

use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;

/// How many pieces of work can be ready or waiting, for each thread. This keeps a fast
/// reader from filling the memory.
const AHEAD: usize = 4;

/// The threads to use for `auto`: one less than there are processors, so that one is left
/// for reading and writing. Limits on a container count as fewer processors.
pub fn available() -> usize {
    thread::available_parallelism().map_or(1, |count| count.get() - 1).max(1)
}

/// One piece of work, and where its result must go.
struct Task<Work, Done> {
    work: Work,
    result: Sender<Done>,
}

/// Hands work to the threads.
pub struct Feeder<Work, Done> {
    tasks: SyncSender<Task<Work, Done>>,
    promises: SyncSender<Receiver<Done>>,
}

impl<Work, Done> Feeder<Work, Done> {
    /// Waits if the threads are too far behind. Gives false when nobody wants the results
    /// any more.
    pub fn give(&self, work: Work) -> bool {
        let (result, promise) = channel();
        // The promises are in the order of the input, whichever is kept first.
        self.promises.send(promise).is_ok() && self.tasks.send(Task { work, result }).is_ok()
    }
}

/// The results, in the order that the work was given.
pub struct Ordered<Done> {
    promises: Receiver<Receiver<Done>>,
}

impl<Done> Ordered<Done> {
    /// The next result, or `None` after the last. Calls `before_waiting` if it is not
    /// there yet.
    pub fn next(&self, mut before_waiting: impl FnMut()) -> Option<Result<Done, String>> {
        let promise = match self.promises.try_recv() {
            Err(TryRecvError::Empty) => {
                before_waiting();
                self.promises.recv().ok()?
            }
            promise => promise.ok()?,
        };
        let done = match promise.try_recv() {
            Err(TryRecvError::Empty) => {
                before_waiting();
                promise.recv().ok()
            }
            done => done.ok(),
        };
        Some(done.ok_or_else(|| "one of the threads stopped".to_string()))
    }
}

/// Starts a thread that runs `read`, and others that work on what it gives.
///
/// Nothing waits for these threads. If the results are not wanted after a mistake, the
/// program can end while `read` still waits for input that may never come.
pub fn start<Work: Send + 'static, Done: Send + 'static>(
    count: usize,
    read: impl FnOnce(Feeder<Work, Done>) + Send + 'static,
    work: impl Fn(Work) -> Done + Send + Sync + 'static,
) -> Ordered<Done> {
    let (tasks, waiting) = sync_channel::<Task<Work, Done>>(count * AHEAD);
    let (promises, ordered) = sync_channel(count * AHEAD);
    let waiting = Arc::new(Mutex::new(waiting));
    let work = Arc::new(work);
    for _ in 0..count {
        let (waiting, work) = (waiting.clone(), work.clone());
        thread::spawn(move || loop {
            // The lock is only for taking a task, and is gone when the work starts.
            let task = waiting.lock().expect("no thread stops while it has this").recv();
            let Ok(task) = task else { return };
            let _ = task.result.send(work(task.work));
        });
    }
    thread::spawn(move || read(Feeder { tasks, promises }));
    Ordered { promises: ordered }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn results_are_in_the_order_of_the_work() {
        let read = |feeder: Feeder<u64, u64>| {
            for number in 0..200 {
                assert!(feeder.give(number));
            }
        };
        let results = start(8, read, |number| {
            // The first of every few takes longest.
            thread::sleep(Duration::from_micros(500 * (7 - number % 8)));
            number * 2
        });
        let all: Vec<_> = std::iter::from_fn(|| results.next(|| {})).map(Result::unwrap).collect();
        assert_eq!(all, (0..200).map(|number| number * 2).collect::<Vec<_>>());
    }

    #[test]
    fn the_reader_learns_that_nobody_listens() {
        let (sender, stopped) = channel();
        let read = move |feeder: Feeder<(), ()>| {
            while feeder.give(()) {}
            sender.send(()).unwrap();
        };
        let results = start(2, read, |()| ());
        results.next(|| {}).unwrap().unwrap();
        drop(results);
        stopped.recv_timeout(Duration::from_secs(10)).unwrap();
    }
}
