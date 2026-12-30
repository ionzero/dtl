//! Where the records come from: text in one of the formats, or a database.

use super::sqlite::Rows;
use super::{records, Record};
use crate::args::Args;
use crate::plan::{Format, Plan};
use crate::stream::{Shared, Watched};
use std::fs::File;
use std::io::{self, BufReader, Read};

pub enum Source {
    Text(Box<dyn Read + Send>),
    Rows(Rows),
}

impl Source {
    pub fn open(plan: &Plan, args: &Args) -> Result<Self, String> {
        let file = args.input.as_deref().filter(|file| *file != "-");
        Ok(match file {
            Some(file) if plan.input == Format::Sqlite => {
                Source::Rows(Rows::open(file, args.table.as_deref(), args.query.as_deref())?)
            }
            Some(file) => {
                Source::Text(Box::new(File::open(file).map_err(|error| error.to_string())?))
            }
            None => Source::Text(Box::new(io::stdin())),
        })
    }

    /// Gives each record to `handle`, until there is an error. Sends out `output` before it
    /// waits for more input.
    pub fn each<E>(
        self,
        plan: &Plan,
        strict_json: bool,
        output: Option<Shared>,
        mut handle: impl FnMut(Record) -> Result<(), E>,
    ) -> Result<(), E> {
        match (self, output) {
            (Source::Rows(rows), _) if plan.read_all => handle(Record::Ready(rows.all())),
            (Source::Rows(rows), _) => rows.each(|row| handle(Record::Ready(row))),
            (Source::Text(reader), Some(output)) => {
                let reader = BufReader::new(Watched { reader, output });
                records(reader, plan, strict_json).try_for_each(handle)
            }
            (Source::Text(reader), None) => {
                records(BufReader::new(reader), plan, strict_json).try_for_each(handle)
            }
        }
    }
}
