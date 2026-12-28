//! Reading the command line.

/// Everything that was asked for. `None` means it was not mentioned.
#[derive(Debug, Default, PartialEq)]
pub struct Args {
    pub execute: Option<String>,
    pub transform_file: Option<String>,
    pub transform: Option<String>,
    pub preserve_undefined: bool,
    pub read_mode: Option<String>,
    pub output_file: Option<String>,
    pub columns: Option<Vec<String>>,
    pub delimiter: Option<String>,
    pub input_delimiter: Option<String>,
    pub input_type: Option<String>,
    pub output_type: Option<String>,
    pub unix: bool,
    pub pretty: Option<usize>,
    pub condensed: bool,
    pub apply_to_array: bool,
    pub strict_json: bool,
    pub skip_header: bool,
    pub validate: Option<String>,
    pub version: bool,
    pub help: bool,
    pub input: Option<String>,
}

const TYPES: [&str; 7] = ["auto", "csv", "csv-objects", "json", "json-lines", "yaml", "unix"];
const READ_MODES: [&str; 2] = ["line", "all"];
const DEFAULT_INDENT: usize = 4;

/// The most that JavaScript's JSON.stringify() indents.
const MAX_INDENT: usize = 10;

pub fn parse(words: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut args = Args::default();
    let mut words = words.into_iter().peekable();
    let mut only_files = false;
    while let Some(word) = words.next() {
        if only_files || !word.starts_with('-') || word == "-" {
            if let Some(first) = &args.input {
                return Err(format!("only one input file can be read, not {first} and {word}"));
            }
            args.input = Some(word);
            continue;
        }
        // `--name=value` is the same as `--name value`.
        let (name, joined) = match word.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name, Some(value.to_string())),
            _ => (word.as_str(), None),
        };
        if name == "-p" || name == "--pretty" {
            // The size is optional, so the next word is one only if it is a number.
            let next = joined.or_else(|| words.next_if(|next| next.parse::<usize>().is_ok()));
            let size = next.map(|size| size.parse().map_err(|_| format!("{size} is not a size")));
            args.pretty = Some(size.transpose()?.unwrap_or(DEFAULT_INDENT).min(MAX_INDENT));
            continue;
        }
        let has_value = joined.is_some();
        let mut value = || {
            let value = joined.clone().or_else(|| words.next());
            value.ok_or_else(|| format!("{name} needs a value"))
        };
        match name {
            "-e" | "--execute" => args.execute = Some(value()?),
            "-f" | "--transform-file" => args.transform_file = Some(value()?),
            "-n" | "--transform" => args.transform = Some(value()?),
            "-m" | "--read-mode" => args.read_mode = Some(one_of(&READ_MODES, name, value()?)?),
            "-o" | "--output-file" => args.output_file = Some(value()?),
            "-C" | "--csv-columns" => args.columns = Some(columns(&value()?)),
            "-d" | "--delim" => args.delimiter = Some(value()?),
            "-id" | "--idelim" => args.input_delimiter = Some(value()?),
            "-I" | "--input-type" => args.input_type = Some(one_of(&TYPES, name, value()?)?),
            "-O" | "--output-type" => args.output_type = Some(one_of(&TYPES, name, value()?)?),
            "--validate" => args.validate = Some(value()?),
            flag if has_value => return Err(format!("{flag} does not take a value")),
            "-N" | "--preserve-undefined" => args.preserve_undefined = true,
            "-u" | "--unix" => args.unix = true,
            "-c" | "--condensed" => args.condensed = true,
            "-a" | "--apply_to_array" => args.apply_to_array = true,
            "-s" | "--strict-json" => args.strict_json = true,
            "-S" | "--skipheader" => args.skip_header = true,
            "-V" | "--version" => args.version = true,
            "-h" | "--help" | "--get-help" => args.help = true,
            // Accepted by the JavaScript tool, where it does nothing.
            "-v" | "--verbose" => {}
            "--" => only_files = true,
            "--init" | "--init-file" => {
                return Err("--init loads JavaScript, which this version cannot run".into());
            }
            unknown => return Err(format!("unknown option {unknown}")),
        }
    }
    Ok(args)
}

fn one_of(choices: &[&str], name: &str, value: String) -> Result<String, String> {
    if choices.contains(&value.as_str()) {
        Ok(value)
    } else {
        Err(format!("{name} can be {}, not {value}", choices.join(", ")))
    }
}

/// Splits at commas, each of which can have one space after it.
fn columns(list: &str) -> Vec<String> {
    list.split(',')
        .enumerate()
        .map(|(at, name)| if at > 0 { name.strip_prefix(' ').unwrap_or(name) } else { name })
        .map(String::from)
        .collect()
}
