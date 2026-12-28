//! Loading files of every type that `dtl` reads, and saving results.

use crate::args::Args;
use crate::failure::Failure;
use crate::input;
use crate::output::Output;
use crate::plan::plan;
use crate::stream::Shared;
use dtl::Value;
use std::fs::File;
use std::io::BufReader;

/// A file that was loaded, so that it can be loaded again.
#[derive(Clone)]
pub struct Load {
    pub file: String,
    pub input_type: Option<String>,
    /// Read rows of CSV as lists, and put anything that is not a list in one.
    pub as_list: bool,
}

impl Load {
    pub fn read(&self) -> Result<Value, String> {
        let is_csv = [".csv", ".tsv"].iter().any(|end| self.file.ends_with(end));
        let input_type = match &self.input_type {
            None if self.as_list && is_csv => Some("csv".to_string()),
            known => known.clone(),
        };
        let mut args = Args { input: Some(self.file.clone()), input_type, ..Args::default() };
        if self.file.ends_with(".tsv") {
            args.input_delimiter = Some("\t".to_string());
        }
        let mut plan = plan(&args, false);
        plan.read_all = true;
        let reader = BufReader::new(File::open(&self.file).map_err(|error| error.to_string())?);
        let records = input::records(reader, &plan, false).collect::<Result<Vec<_>, _>>();
        let records = records.map_err(|error| match plan.input_is_guess {
            true => format!("{error}\nIf it is not JSON, start dtlr with -I to say what it is."),
            false => error,
        })?;
        let is_document = plan.input_is_one_document();
        Ok(match (is_document, self.as_list, records) {
            (true, as_list, mut records) => match records.pop().unwrap_or_default() {
                list @ Value::Array(_) => list,
                single if as_list => vec![single].into(),
                single => single,
            },
            (false, _, records) => records.into(),
        })
    }
}

/// Writes a value to a file, in the format that the name of the file says.
pub fn save(value: &Value, file: &str) -> Result<(), String> {
    let args = Args { output_file: Some(file.to_string()), ..Args::default() };
    let mut plan = plan(&args, false);
    // Each item of a list is a record.
    plan.read_all = true;
    let mut output = Output::new(Shared::new(args.output_file.clone()), &plan, &args);
    let written = match value {
        Value::Array(items) if plan.write_each => {
            items.iter().try_for_each(|item| output.write(item))
        }
        value => output.write(value.clone()),
    };
    written.and_then(|()| output.finish()).map_err(|error| error.to_string())
}

/// A path as a person types it: maybe in quotes, and maybe starting with `~`.
pub fn path(typed: &str) -> String {
    let typed = typed.trim();
    let inside = |mark| typed.strip_prefix(mark)?.strip_suffix(mark);
    let path = inside('"').or_else(|| inside('\'')).unwrap_or(typed);
    match (path.strip_prefix("~/"), std::env::var("HOME")) {
        (Some(rest), Ok(home)) => format!("{home}/{rest}"),
        _ => path.to_string(),
    }
}

pub fn message(failure: Failure) -> String {
    failure.1
}
