//! Makes sure that the manual pages say what the commands do.
#![cfg(unix)]

mod support;

use dtl_cli::repl::commands::COMMANDS;
use std::fs;
use std::path::Path;
use support::dtl;

const DTL: &str = include_str!("../man/dtl.1");
const DTLR: &str = include_str!("../man/dtlr.1");

/// How the pages write characters that `man` changes into others that look the same.
const ESCAPES: [(&str, &str); 7] = [
    ("\\(aq", "'"),
    ("\\(ga", "`"),
    ("\\(ha", "^"),
    ("\\(ti", "~"),
    ("\\-", "-"),
    ("\\&", ""),
    ("\\e", "\\"),
];

/// The lines of each block in a page that is shown as it is.
fn blocks(page: &str) -> Vec<Vec<String>> {
    let blocks = page.split("\n.Bd -literal -offset indent\n").skip(1);
    blocks
        .map(|block| {
            let (block, _) = block.split_once("\n.Ed").expect("each block ends");
            block.lines().map(readable).collect()
        })
        .collect()
}

fn readable(line: &str) -> String {
    let bare = ESCAPES.iter().fold(line.to_string(), |line, (escape, _)| line.replace(escape, ""));
    assert!(!bare.contains(['\'', '`', '^', '~', '-', '\\']), "needs an escape: {line}");
    ESCAPES.iter().fold(line.to_string(), |line, (escape, text)| line.replace(escape, text))
}

/// The entries in a block: what a person types after the prompt, and what comes out. A line
/// that ends with a backslash continues on the next.
fn entries(block: &[String], prompt: &str) -> Vec<(String, String)> {
    let mut entries: Vec<(String, String)> = Vec::new();
    let mut continues = false;
    for line in block {
        if let Some(typed) = line.strip_prefix(prompt) {
            entries.push((typed.to_string(), String::new()));
        } else if let Some((typed, output)) = entries.last_mut() {
            let part = if continues { typed } else { output };
            // The output has an end of line after each line, and what is typed between two.
            if continues {
                part.push('\n');
            }
            part.push_str(line);
            if !continues {
                part.push('\n');
            }
        }
        continues = line.ends_with('\\') && entries.last().is_some_and(|last| last.1.is_empty());
    }
    entries
}

/// Runs something in the shell, with these commands in front of all others.
fn shell(command: &str, folder: &Path) -> String {
    let commands = Path::new(env!("CARGO_BIN_EXE_dtl")).parent().unwrap();
    let path = format!("{}:{}", commands.display(), std::env::var("PATH").unwrap());
    let result = std::process::Command::new("sh")
        .args(["-c", command])
        .current_dir(folder)
        .env("PATH", path)
        .output()
        .unwrap();
    String::from_utf8(result.stdout).unwrap() + &String::from_utf8(result.stderr).unwrap()
}

/// Runs all the examples in a page, with the files that the page shows with `cat`. Gives
/// how many there were.
fn run_examples(page: &str, name: &str) -> usize {
    let folder = std::env::temp_dir().join(format!("dtl-manual-{name}-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let blocks = blocks(page);
    let commands: Vec<_> = blocks.iter().flat_map(|block| entries(block, "$ ")).collect();
    for (command, content) in &commands {
        if let Some(file) = command.strip_prefix("cat ") {
            fs::write(folder.join(file), content).unwrap();
        }
    }
    for (command, expected) in &commands {
        // The help ends with an empty line, which a page does not show.
        assert_eq!(shell(command, &folder).trim_end(), expected.trim_end(), "{command}");
    }
    let sessions = blocks.iter().map(|block| entries(block, "DTL> "));
    let sessions: Vec<_> = sessions.filter(|session| !session.is_empty()).collect();
    for session in &sessions {
        let (typed, expected): (Vec<_>, Vec<_>) = session.iter().cloned().unzip();
        fs::write(folder.join("typed"), typed.join("\n")).unwrap();
        let output = shell("dtlr -s people.json < typed", &folder);
        let (_loaded, output) = output.split_once('\n').unwrap();
        assert_eq!(output, expected.concat(), "{typed:?}");
    }
    fs::remove_dir_all(folder).unwrap();
    commands.len() + sessions.len()
}

#[test]
fn every_example_gives_what_the_page_shows() {
    assert!(run_examples(DTL, "dtl") > 10);
    assert!(run_examples(DTLR, "dtlr") > 3);
}

/// Finds an option in a page, such as `.It Fl p , Fl Fl pretty`.
#[track_caller]
fn has_option(page: &str, option: &str) {
    let macros = match option.strip_prefix("--") {
        Some(long) => format!("Fl Fl {long}"),
        None => format!("Fl {}", &option[1..]),
    };
    let is_about = |line: &str| {
        line.starts_with(".It ") && format!("{line} ").contains(&format!(" {macros} "))
    };
    assert!(page.lines().any(is_about), "{option} is not in the page");
}

#[test]
fn every_option_and_command_is_in_a_page() {
    let pages = [
        (DTL, dtl(&["--help"], "").output),
        (DTLR, support::run(env!("CARGO_BIN_EXE_dtlr"), &["--help"], "", &[]).output),
    ];
    for (page, help) in pages {
        let options = help.lines().filter(|line| line.trim_start().starts_with('-'));
        let options = options.flat_map(|line| line.split_whitespace().take(2));
        // "-" and "- line" are part of the lists in the help, and "-p [n]" has no long name.
        let options: Vec<_> =
            options.filter(|word| word.starts_with('-') && word.len() > 1).collect();
        assert!(options.len() > 5);
        options.iter().for_each(|option| has_option(page, option));
    }
    for command in &COMMANDS {
        let name = format!(".{}", command.name);
        let is_about = |line: &str| {
            line.starts_with(".It Ic") && line.split_whitespace().any(|word| word == name)
                || line == format!(".Ic {name}")
        };
        assert!(DTLR.lines().any(is_about), "{name} is not in the page");
    }
}
