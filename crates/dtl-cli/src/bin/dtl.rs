//! The `dtl` command. It takes the same options as the one in dtl-js.

use dtl::values::Object;
use dtl::{Engine, Options, Settings, Value};
use dtl_cli::args::{self, Args};
use dtl_cli::failure::{unreadable, usage, written, Failure};
use dtl_cli::output::Output;
use dtl_cli::plan::{plan, Format, Plan};
use dtl_cli::stream::{Shared, Watched};
use dtl_cli::{input, transform};
use std::fs::File;
use std::io::{self, BufReader, IsTerminal, Read, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let result = args::parse(std::env::args().skip(1)).map_err(usage).and_then(|args| match args {
        Args { help: true, .. } => print(include_str!("../help.txt")),
        Args { version: true, .. } => print(concat!(env!("CARGO_PKG_VERSION"), "\n")),
        Args { validate: Some(file), .. } => validate(&file),
        args => run(&args),
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure(code, message)) => {
            if !message.is_empty() {
                eprintln!("dtl: {message}");
            }
            ExitCode::from(code)
        }
    }
}

fn print(text: &str) -> Result<(), Failure> {
    written(io::stdout().write_all(text.as_bytes()))
}

fn validate(file: &str) -> Result<(), Failure> {
    let transform = dtl::values::to_json(&transform::from_file(file, false)?).unwrap_or_default();
    let report = Engine::new().validate(&transform);
    print(&format!("{}\n", serde_json::to_string_pretty(&report).expect("it is plain data")))?;
    if report.is_valid() {
        Ok(())
    } else {
        Err(usage(""))
    }
}

fn run(args: &Args) -> Result<(), Failure> {
    let (transforms, name) = transforms(args)?;
    let plan = plan(args, io::stdout().is_terminal());
    let output = Shared::new(args.output_file.clone());
    let source = args.input.as_deref().filter(|file| *file != "-");
    let reader: Box<dyn Read> = match source {
        Some(file) => {
            Box::new(File::open(file).map_err(|e| unreadable(format!("cannot read {file}: {e}")))?)
        }
        None => Box::new(io::stdin()),
    };
    let reader = BufReader::new(Watched { reader, output: output.clone() });
    let engine = Engine::new();
    let debug = |label: &str, value: &Value| {
        let shown = dtl::values::to_json(value).map_or("undefined".into(), |json| json.to_string());
        eprintln!("{label}: {shown}");
    };
    // These protect servers. Here, large files are what the tool is for.
    let settings = Settings { max_value_size: None, max_total_size: None, ..Settings::default() };
    let options = Options { debug: &debug, settings: Some(settings), ..Options::default() };
    let mut results = Output::new(output, &plan, args);
    let source = source.unwrap_or("standard input");
    for (at, record) in input::records(reader, &plan, args.strict_json).enumerate() {
        let record = record.map_err(|error| unreadable(explain(source, &plan, &error)))?;
        let result = engine.apply(&record, &transforms, Some(&name), &options);
        let place = if at > 0 { format!("record {}: ", at + 1) } else { String::new() };
        written(results.write(result.map_err(|error| usage(format!("{place}{error}")))?))?;
    }
    written(results.finish())
}

fn explain(source: &str, plan: &Plan, error: &str) -> String {
    let hint = "\nIf it is not JSON, use -I to say what kind of file it is.";
    format!("cannot read {source}: {error}{}", if plan.input_is_guess { hint } else { "" })
}

/// The transforms to use, and the name of the one to start with.
fn transforms(args: &Args) -> Result<(Value, String), Failure> {
    let transforms = match (&args.transform_file, &args.execute) {
        (Some(file), _) => transform::from_file(file, args.strict_json)?,
        (None, Some(source)) => transform::from_text(source, args.strict_json),
        // Plain text goes through unchanged, and `$0` is the whole line.
        (None, None) => {
            let to_text = plan(args, false);
            let is_unix = |format| format == Format::Unix;
            let is_text = is_unix(to_text.input) && is_unix(to_text.output);
            Value::text(if is_text { "(: $0 :)" } else { "(: $. :)" })
        }
    };
    let mut transforms = match transforms {
        Value::Object(named) => named,
        single => [("out".into(), single)].into_iter().collect::<Object>(),
    };
    let name = args.transform.as_deref().unwrap_or("out");
    if transforms.get(name).is_none() {
        return Err(usage(format!("there is no transform named {name}")));
    }
    if !args.apply_to_array {
        return Ok((Value::Object(transforms), name.to_string()));
    }
    let each = "apply_to_array";
    let source = Value::text(format!("(: map($. '(: $item -> `{name}` :)') :)"));
    transforms.extend([(each.into(), source)]);
    Ok((Value::Object(transforms), each.to_string()))
}
