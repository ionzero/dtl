//! Running the commands.
// Each test file uses a different part of this module.
#![allow(dead_code)]

use std::io::Write;
use std::process::{Command, Stdio};

pub struct Outcome {
    pub code: i32,
    pub output: String,
    pub errors: String,
}

/// Runs `dtl` in `tests/files`.
pub fn dtl(args: &[&str], input: &str) -> Outcome {
    run(env!("CARGO_BIN_EXE_dtl"), args, input, &[])
}

/// Runs a program in `tests/files`.
pub fn run(program: &str, args: &[&str], input: &str, variables: &[(&str, &str)]) -> Outcome {
    let mut command = Command::new(program)
        .args(args)
        .envs(variables.iter().copied())
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/files"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The command can finish without reading its input.
    let _ = command.stdin.take().unwrap().write_all(input.as_bytes());
    let result = command.wait_with_output().unwrap();
    Outcome {
        code: result.status.code().unwrap(),
        output: String::from_utf8(result.stdout).unwrap(),
        errors: String::from_utf8(result.stderr).unwrap(),
    }
}
