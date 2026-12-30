//! The `dtl` command. It takes the same options as the one in dtl-js.

use dtl::Engine;
use dtl_cli::args::{self, Args};
use dtl_cli::failure::{usage, written, Failure};
use dtl_cli::job::Job;
use dtl_cli::plan::plan;
use dtl_cli::transform;
use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;

/// The one of the system can be very slow if one thread reads data and another is done
/// with it. CSV on two threads was slower than on one.
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    let result = args::parse(std::env::args().skip(1)).map_err(usage).and_then(|args| match args {
        Args { help: true, .. } => print(include_str!("../help.txt")),
        Args { version: true, .. } => print(concat!(env!("CARGO_PKG_VERSION"), "\n")),
        Args { validate: Some(file), .. } => validate(&file),
        args => run(args),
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

fn run(args: Args) -> Result<(), Failure> {
    let plan = plan(&args, io::stdout().is_terminal());
    plan.check_tables(&args).map_err(usage)?;
    dtl_cli::run::run(Job::new(plan, args)?)
}
