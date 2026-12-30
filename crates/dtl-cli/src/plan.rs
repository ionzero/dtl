//! Working out what to do from the command line and the names of the files.

use crate::args::Args;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Format {
    /// Rows as lists.
    Csv,
    /// Rows as objects, named by the first row. The same as `Csv` for output.
    CsvObjects,
    Json,
    JsonLines,
    Yaml,
    /// Words on lines, as the usual Unix commands write.
    Unix,
    /// Rows of a table, as objects.
    Sqlite,
}

#[derive(Debug, PartialEq)]
pub struct Plan {
    pub input: Format,
    pub output: Format,
    /// The file type was not known, so it was taken to be JSON.
    pub input_is_guess: bool,
    /// Run the transform once on all of the input, not once for each record.
    pub read_all: bool,
    /// Write each result as it is made, not all of them together at the end.
    pub write_each: bool,
    /// `None` splits at white space, for Unix text.
    pub input_delimiter: Option<String>,
    pub delimiter: String,
    /// Spaces for each level of JSON. 0 puts it on one line.
    pub indent: usize,
    pub color: bool,
}

impl Plan {
    /// Whether the input is one value, when all of it is read at once.
    pub fn input_is_one_document(&self) -> bool {
        !matches!(self.input, Format::JsonLines | Format::Unix)
    }

    /// Whether each result becomes text that does not depend on the others.
    pub fn writes_text_for_each(&self) -> bool {
        self.write_each && self.output != Format::Sqlite
    }

    /// Finds options about tables that do not fit the formats.
    pub fn check_tables(&self, args: &Args) -> Result<(), String> {
        let wants_input = args.table.is_some() || args.query.is_some();
        let has_file = |file: &Option<String>, stream: &str| {
            file.as_deref().is_some_and(|file| file != stream)
        };
        let problem = if self.input != Format::Sqlite && wants_input {
            "-t and -q are for SQLite, and the input is not SQLite"
        } else if self.input == Format::Sqlite && !has_file(&args.input, "-") {
            "SQLite can only be read from a file, not from standard input"
        } else if args.table.is_some() && args.query.is_some() {
            "use a table (-t) or a query (-q), not both"
        } else if self.output != Format::Sqlite && args.output_table.is_some() {
            "-T is for SQLite, and the output is not SQLite"
        } else if self.output == Format::Sqlite && !has_file(&args.output_file, "stdout") {
            "SQLite can only be written to a file: name it with -o"
        } else if self.output == Format::Sqlite && args.output_table.is_none() {
            "name the table to write to with -T"
        } else {
            return Ok(());
        };
        Err(problem.to_string())
    }
}

fn named(name: &str) -> Option<Format> {
    Some(match name {
        "csv" => Format::Csv,
        "csv-objects" => Format::CsvObjects,
        "json" => Format::Json,
        "json-lines" => Format::JsonLines,
        "yaml" => Format::Yaml,
        "unix" => Format::Unix,
        "sqlite" => Format::Sqlite,
        _ => return None,
    })
}

/// The format of a file and its delimiter, by the end of its name.
fn by_extension(file: &str) -> Option<(Format, &'static str)> {
    Some(match file.rsplit_once('.')?.1 {
        "json" => (Format::Json, ","),
        "jsonl" | "jsonlines" => (Format::JsonLines, ","),
        "csv" => (Format::CsvObjects, ","),
        "tsv" => (Format::CsvObjects, "\t"),
        "yaml" | "yml" => (Format::Yaml, ","),
        "unix" => (Format::Unix, " "),
        "db" | "sqlite" | "sqlite3" => (Format::Sqlite, ","),
        _ => return None,
    })
}

pub fn plan(args: &Args, to_terminal: bool) -> Plan {
    let from_stdin = args.input.as_deref().is_none_or(|file| file == "-");
    let asked = |name: &Option<String>| name.as_deref().and_then(named);
    let unix = args.unix.then_some(Format::Unix);
    let asked_input = asked(&args.input_type).or(unix);
    let known_input = by_extension(args.input.as_deref().unwrap_or("-"));
    let (input, usual_input_delimiter) = match (asked_input, known_input) {
        (Some(input), _) => (input, ","),
        (None, _) if from_stdin => (Format::Unix, ","),
        (None, Some(known)) => known,
        (None, None) => (Format::Json, ","),
    };
    let known_output = args.output_file.as_deref().and_then(by_extension);
    let from_plain_text = from_stdin && asked_input.is_none();
    let (output, usual_delimiter) = match (asked(&args.output_type).or(unix), known_output) {
        (Some(output), _) => (output, ","),
        (None, Some(known)) => known,
        (None, None) if from_plain_text => (Format::Unix, ","),
        (None, None) => (Format::Json, ","),
    };
    let read_all = match args.read_mode.as_deref() {
        Some(mode) => mode == "all",
        None => input == Format::Json,
    };
    let write_each = match output {
        Format::JsonLines | Format::Unix | Format::Sqlite => true,
        Format::Csv | Format::CsvObjects => args.columns.is_some(),
        Format::Json | Format::Yaml => false,
    };
    let usual_indent = if to_terminal && output != Format::JsonLines { 4 } else { 0 };
    let is_unix = |format| format == Format::Unix;
    Plan {
        input,
        output,
        input_is_guess: asked_input.is_none() && !from_stdin && known_input.is_none(),
        read_all,
        write_each,
        input_delimiter: args
            .input_delimiter
            .clone()
            .or_else(|| (!is_unix(input)).then(|| usual_input_delimiter.to_string())),
        delimiter: args
            .delimiter
            .clone()
            .unwrap_or_else(|| if is_unix(output) { " " } else { usual_delimiter }.to_string()),
        indent: if args.condensed { 0 } else { args.pretty.unwrap_or(usual_indent) },
        color: to_terminal && !args.condensed,
    }
}
