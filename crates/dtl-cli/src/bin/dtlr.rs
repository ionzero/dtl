//! The `dtlr` command: explore data, try expressions, and learn DTL.

use dtl_cli::repl::commands::{self, Next};
use dtl_cli::repl::editor::{is_unfinished, Assistant};
use dtl_cli::repl::load::Load;
use dtl_cli::repl::session::STOP;
use dtl_cli::repl::{Screen, Session};
use rustyline::completion::FilenameCompleter;
use rustyline::error::ReadlineError;
use rustyline::{CompletionType, Config, Editor};
use std::cell::RefCell;
use std::io::{BufRead, IsTerminal};
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::atomic::Ordering::SeqCst;

const HELP: &str = "Usage: dtlr [options] [inputfile]

 -a                  - Load the file as a list, with rows of CSV as lists
 -I --input-type     - What the file is, if its name does not say: csv,
                       csv-objects, json, json-lines, yaml, unix or sqlite
 -t --table <name>   - Load only this table of an SQLite file
 -q --query <sql>    - Load the result of this query on an SQLite file
 -p                  - Print the input at the start
 -s                  - Skip the welcome and the suggestions
 -H --no-history     - Do not save the lines that you type
 -V --version        - Show the version and exit
 -h --help           - Show this help and exit

Lines are saved in ~/.dtlr_history, or the file that DTLR_HISTORY_FILE names.
If DTLR_HISTORY_FILE is empty, they are not saved.";

#[derive(Default)]
struct Args {
    file: Option<String>,
    input_type: Option<String>,
    as_list: bool,
    print_input: bool,
    is_quiet: bool,
    table: Option<String>,
    query: Option<String>,
    no_history: bool,
}

/// Gives a message instead, and whether it is an error, if there is nothing to
/// start.
fn read_args() -> Result<Args, (String, bool)> {
    let mut args = Args::default();
    let mut words = std::env::args().skip(1);
    while let Some(word) = words.next() {
        match word.as_str() {
            "-h" | "--help" | "--get-help" => return Err((HELP.to_string(), false)),
            "-V" | "--version" => return Err((env!("CARGO_PKG_VERSION").to_string(), false)),
            "-a" | "--as-arrays" => args.as_list = true,
            "-p" | "--print-now" => args.print_input = true,
            "-s" | "--skip-suggestions" => args.is_quiet = true,
            "-H" | "--no-history" => args.no_history = true,
            "-I" | "--input-type" | "-t" | "--table" | "-q" | "--query" => {
                // These are the same as in `dtl`.
                let words = [Some(word), words.next()].into_iter().flatten();
                let same = dtl_cli::args::parse(words).map_err(|error| (error, true))?;
                args.input_type = same.input_type.or(args.input_type);
                args.table = same.table.or(args.table);
                args.query = same.query.or(args.query);
            }
            "--init" | "--init-file" => {
                return Err((
                    "--init loads JavaScript, which this version cannot run".into(),
                    true,
                ));
            }
            option if option.starts_with('-') && option != "-" => {
                return Err((format!("unknown option {option}"), true));
            }
            _ if args.file.is_some() => return Err(("only one file can be loaded".into(), true)),
            _ => args.file = Some(word),
        }
    }
    if args.file.is_none() && (args.table.is_some() || args.query.is_some()) {
        return Err(("-t and -q need an SQLite file".into(), true));
    }
    Ok(args)
}

fn main() -> ExitCode {
    let args = match read_args() {
        Ok(args) => args,
        Err((message, false)) => {
            println!("{message}");
            return ExitCode::SUCCESS;
        }
        Err((message, true)) => {
            eprintln!("dtlr: {message}");
            return ExitCode::FAILURE;
        }
    };
    let is_terminal = std::io::stdout().is_terminal();
    let color = is_terminal && std::env::var_os("NO_COLOR").is_none();
    let screen = Screen { is_terminal, color };
    let mut session = Session::default();
    if !args.is_quiet {
        println!("DTL, the Data Transformation Language. Copyright (c) 2013-2026 Jay Kuri");
        println!("Type an expression, or .help for help. Tab completes. Ctrl-D leaves.\n");
    }
    if let Some(file) = args.file {
        let load = Load {
            file,
            input_type: args.input_type,
            as_list: args.as_list,
            table: args.table,
            query: args.query,
        };
        if let Err(problem) = commands::load(&mut session, &screen, load) {
            eprintln!("dtlr: {problem}");
            return ExitCode::from(2);
        }
    } else if !args.is_quiet {
        commands::describe_input(&session, &screen);
        println!("This is an example. Use .load and a file name to load your own.");
    }
    if args.print_input {
        screen.value(&session.input, false);
    }
    if !args.is_quiet {
        println!();
        commands::suggest(&session, &screen);
    }
    // Ctrl-C stops an expression that is running, and not the program.
    let _ = ctrlc::set_handler(|| STOP.store(true, SeqCst));
    if std::io::stdin().is_terminal() {
        interact(session, &screen, !args.no_history)
    } else {
        follow(&mut session, &screen);
        ExitCode::SUCCESS
    }
}

/// Does what a file or another program says, a line at a time.
fn follow(session: &mut Session, screen: &Screen) {
    let mut entry = String::new();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        entry.push_str(&line);
        if is_unfinished(&entry) {
            entry.push('\n');
            // Another line ending here would be an empty line.
            if !line.is_empty() {
                continue;
            }
        }
        if commands::perform(session, screen, &std::mem::take(&mut entry)) == Next::Exit {
            return;
        }
    }
    if !entry.is_empty() {
        commands::perform(session, screen, &entry);
    }
}

/// Where the lines of other sessions are. An empty name means nowhere.
fn history_file() -> Option<PathBuf> {
    if let Some(named) = std::env::var_os("DTLR_HISTORY_FILE") {
        return Some(PathBuf::from(named)).filter(|file| !file.as_os_str().is_empty());
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(PathBuf::from(home).join(".dtlr_history"))
}

fn interact(session: Session, screen: &Screen, saves_history: bool) -> ExitCode {
    let config =
        Config::builder().completion_type(CompletionType::List).auto_add_history(true).build();
    let session = Rc::new(RefCell::new(session));
    let mut editor: Editor<Assistant, _> = match Editor::with_config(config) {
        Ok(editor) => editor,
        Err(error) => {
            eprintln!("dtlr: cannot read from this terminal: {error}");
            return ExitCode::FAILURE;
        }
    };
    editor.set_helper(Some(Assistant {
        session: session.clone(),
        files: FilenameCompleter::new(),
        color: screen.color,
    }));
    let history = history_file();
    if let Some(file) = &history {
        let _ = editor.load_history(file); // There is none the first time.
    }
    loop {
        match editor.readline("DTL> ") {
            Ok(line) => {
                if commands::perform(&mut session.borrow_mut(), screen, &line) == Next::Exit {
                    break;
                }
            }
            // Ctrl-C drops the line.
            Err(ReadlineError::Interrupted) => {}
            Err(_) => break,
        }
    }
    let history = history.filter(|_| saves_history);
    if let Some(problem) = history.and_then(|file| editor.save_history(&file).err()) {
        eprintln!("dtlr: cannot save the history: {problem}");
    }
    ExitCode::SUCCESS
}
