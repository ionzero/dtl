//! Handing text to other programs: an editor, or a pager.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Opens some text in the person's editor, and gives what they made of it.
pub fn edit(text: &str) -> Result<String, String> {
    let named = |name| std::env::var(name).ok().filter(|value: &String| !value.is_empty());
    let editor = named("VISUAL").or_else(|| named("EDITOR")).unwrap_or("vi".to_string());
    let file = temporary_file();
    let edited = write_private(&file, &format!("{text}\n"))
        .and_then(|()| run(&editor, &file))
        .and_then(|()| std::fs::read_to_string(&file));
    let _ = std::fs::remove_file(&file);
    edited.map_err(|error| format!("cannot edit with {editor}: {error}"))
}

/// The setting can have options in it, such as `code --wait`.
fn run(editor: &str, file: &PathBuf) -> std::io::Result<()> {
    let status = if cfg!(windows) {
        Command::new(editor).arg(file).status()?
    } else {
        Command::new("sh").arg("-c").arg(format!("{editor} \"$1\"")).arg("sh").arg(file).status()?
    };
    if status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other("it reported a failure"))
    }
}

/// Makes a file that only this person can read, because there can be data in it.
fn write_private(file: &PathBuf, text: &str) -> std::io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(file)?.write_all(text.as_bytes())
}

fn temporary_file() -> PathBuf {
    let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let time = time.map_or(0, |time| time.as_nanos());
    std::env::temp_dir().join(format!("dtlr-{}-{time}.dtl", std::process::id()))
}

/// Shows text a page at a time. Prints it if there is no pager.
pub fn page(text: &str) {
    let pager = std::env::var("PAGER").ok().filter(|pager| !pager.is_empty());
    let pager = pager.unwrap_or("less -R".to_string());
    let child = Command::new("sh").arg("-c").arg(&pager).stdin(Stdio::piped()).spawn();
    let Ok(mut child) = child else { return print!("{text}") };
    // The person can leave before the end.
    let _ = child.stdin.take().map(|mut input| input.write_all(text.as_bytes()));
    match child.wait() {
        Ok(status) if status.code() == Some(127) => print!("{text}"), // There is no such program.
        _ => {}
    }
}
