//! Running a job, on one thread or on several.

use crate::failure::{usage, written, Failure};
use crate::input::source::Source;
use crate::input::Record;
use crate::job::Job;
use crate::output::{results, Output, Results};
use crate::stream::Shared;
use crate::threads::{self, Feeder};
use dtl::Value;
use std::io::Write;
use std::sync::Arc;

/// Some records that one thread does together.
struct Batch {
    /// The number of the first record, counting from 1.
    first: usize,
    records: Vec<Record>,
}

/// What a thread made of a batch, up to the first mistake in it.
struct Done {
    made: Made,
    mistake: Option<Failure>,
}

enum Made {
    /// Results that are already in the output format.
    Text(Vec<u8>),
    Values(Vec<Value>),
}

pub fn run(job: Job) -> Result<(), Failure> {
    let output = Shared::new(job.args.output_file.clone());
    // The input first, so that a mistake there does not touch the output.
    let source = Source::open(&job.plan, &job.args).map_err(|error| job.unreadable(&error))?;
    let mut results = match results(output.clone(), &job.plan, &job.args) {
        Ok(results) => results,
        Err(error) => return written(Err(error)),
    };
    if job.engine.settings.threads > 1 {
        on_threads(job, source, output, &mut *results)?;
    } else {
        let hand = job.hand();
        let mut number = 0;
        source.each(&job.plan, job.args.strict_json, Some(output), |record| {
            number += 1;
            written(results.write(hand.transform(number, record)?))
        })?;
    }
    written(results.finish())
}

/// Divides the records over threads. The engine does the same with long lists inside a
/// record. It counts the threads that are busy here, so there are never more in total than
/// were asked for.
fn on_threads(
    job: Job,
    source: Source,
    mut output: Shared,
    results: &mut dyn Results,
) -> Result<(), Failure> {
    let job = Arc::new(job);
    let reader = job.clone();
    let worker = job.clone();
    let done = threads::start(
        job.engine.settings.threads,
        move |feeder| read_batches(&reader, source, &feeder),
        move |batch| do_batch(&worker, batch),
    );
    loop {
        // Someone can be watching, so what is ready goes out before a wait.
        let mut sent = Ok(());
        let next = done.next(|| sent = written(output.flush()));
        sent?;
        let Some(done) = next else { return Ok(()) };
        let Done { made, mistake } = done.map_err(usage)?;
        match made {
            Made::Text(text) => written(output.write_all(&text))?,
            Made::Values(values) => {
                values.into_iter().try_for_each(|value| written(results.write(value)))?;
            }
        }
        if let Some(mistake) = mistake {
            return Err(mistake);
        }
    }
}

/// Reads the input, and divides it.
fn read_batches(job: &Job, source: Source, feeder: &Feeder<Batch, Done>) {
    let size = job.engine.settings.batch_size;
    let mut records = Vec::new();
    let mut first = 1;
    let read = source.each(&job.plan, job.args.strict_json, None, |record| {
        records.push(record);
        if records.len() < size {
            return Ok(());
        }
        let batch = Batch { first, records: std::mem::take(&mut records) };
        first += size;
        feeder.give(batch).then_some(()).ok_or(())
    });
    if read.is_ok() && !records.is_empty() {
        feeder.give(Batch { first, records });
    }
}

fn do_batch(job: &Job, Batch { first, records }: Batch) -> Done {
    let hand = job.hand();
    let mut mistake = None;
    let numbered = (first..).zip(records);
    // Keeps a mistake, and ends the batch there.
    let values = numbered.map_while(|(number, record)| {
        hand.transform(number, record).map_err(|failure| mistake = Some(failure)).ok()
    });
    let made = if job.plan.writes_text_for_each() {
        let mut output = Output::part(Vec::new(), &job.plan, &job.args, first == 1);
        for value in values {
            output.write(value).expect("memory takes everything");
        }
        Made::Text(output.into_text())
    } else {
        Made::Values(values.collect())
    };
    Done { made, mistake }
}
