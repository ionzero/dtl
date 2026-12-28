//! `dtl-parse EXPRESSION` prints a syntax tree as JSON.

use dtl_syntax::{extract, parse};
use std::process::ExitCode;

const USAGE: &str = "Usage: dtl-parse EXPRESSION";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        [expression] if !expression.starts_with("--") => show_tree(expression),
        _ => Err(USAGE.to_string()),
    };
    result.unwrap_or_else(|message| {
        eprintln!("{message}");
        ExitCode::from(2)
    })
}

fn show_tree(expression: &str) -> Result<ExitCode, String> {
    let source = extract(expression).unwrap_or(expression);
    let tree = parse(source).map_err(|error| error.to_string())?;
    println!("{}", to_json(&tree)?);
    Ok(ExitCode::SUCCESS)
}

fn to_json(value: &impl serde::Serialize) -> Result<String, String> {
    serde_json::to_string_pretty(value).map_err(|error| error.to_string())
}
