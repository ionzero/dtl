//! The commands, which start with a dot.

use super::load::{message, path, save, Load};
use super::show::{Color, Screen};
use super::{external, help, shape, suggest, Session};
use crate::output::json::Json;
use crate::output::Style;
use crate::transform::from_file;
use dtl::Value;

pub struct Command {
    pub name: &'static str,
    pub argument: &'static str,
    pub description: &'static str,
}

const fn command(name: &'static str, argument: &'static str, description: &'static str) -> Command {
    Command { name, argument, description }
}

/// In the order that `.help` shows them.
pub const COMMANDS: [Command; 18] = [
    command("load", "file", "Load input: JSON, CSV, YAML, JSON lines, text or SQLite"),
    command("loada", "file", "Load input as a list, with rows of CSV as lists"),
    command("reload", "", "Load the same file again"),
    command("i", "[full]", "Show the input"),
    command("shape", "[expr]", "Show the fields and types in the input, or in a result"),
    command("try", "", "Suggest expressions for this input"),
    command("use", "[expr]", "Make a result the input: the last one, or that of expr"),
    command("view", "", "Look through all of the last result, page by page"),
    command("save", "file", "Save the last result as JSON, CSV or YAML, by the file's name"),
    command("t", "", "Show the current transform"),
    command("edit", "[input]", "Edit the transform, or the input, in your editor"),
    command("import", "file", "Load a transform, and run it"),
    command("clear", "", "Forget the input, the transform and the result"),
    command("helpers", "", "List the helpers"),
    command("help", "[topic]", "Explain a helper or a topic, or search for a word"),
    command("exit", "", "Leave (so does Ctrl-D)"),
    command("quit", "", "The same as .exit"),
    command("input", "[full]", "The same as .i"),
];

/// What to do after a line.
#[derive(PartialEq)]
pub enum Next {
    Continue,
    Exit,
}

/// Does what a line asks for: a command, or an expression to run.
pub fn perform(session: &mut Session, screen: &Screen, line: &str) -> Next {
    let line = line.trim();
    // `.5 + 1` is an expression.
    let command =
        line.strip_prefix('.').filter(|rest| rest.starts_with(|c: char| c.is_alphabetic()));
    let Some(command) = command else {
        if !line.is_empty() {
            session.set_transform(line);
        }
        run(session, screen);
        return Next::Continue;
    };
    let (name, argument) = command.split_once(char::is_whitespace).unwrap_or((command, ""));
    if name == "exit" || name == "quit" {
        return Next::Exit;
    }
    if let Err(problem) = command_named(session, screen, name, argument.trim()) {
        screen.error(&problem);
    }
    Next::Continue
}

fn run(session: &mut Session, screen: &Screen) {
    match session.run() {
        Ok(result) => screen.value(&result, false),
        Err(error) => screen.failure(session, &error),
    }
}

fn command_named(
    session: &mut Session,
    screen: &Screen,
    name: &str,
    argument: &str,
) -> Result<(), String> {
    match name {
        "help" => help::help(session, screen, argument),
        "helpers" => help::helpers(session, screen),
        "clear" => session.clear(),
        "t" => println!("{}", session.transform_text()),
        "i" | "input" => screen.value(&session.input, argument == "full"),
        "shape" if argument.is_empty() => print!("{}", shape::describe(&session.input)),
        "shape" => {
            session.set_transform(argument);
            match session.run() {
                Ok(result) => print!("{}", shape::describe(&result)),
                Err(error) => screen.failure(session, &error),
            }
        }
        "try" => suggest(session, screen),
        "load" | "loada" => {
            let input_type = session.loaded.as_ref().and_then(|load| load.input_type.clone());
            let file = path(needed(argument, "the name of a file")?);
            let as_list = name == "loada";
            load(session, screen, Load { file, input_type, as_list, ..Load::default() })?;
        }
        "reload" => {
            let again = session.loaded.clone().ok_or("no file has been loaded")?;
            load(session, screen, again)?;
        }
        "use" => {
            if !argument.is_empty() {
                session.set_transform(argument);
                if let Err(error) = session.run() {
                    screen.failure(session, &error);
                    return Ok(());
                }
            }
            session.input = session.result.clone();
            describe_input(session, screen);
        }
        "view" => {
            let mut text = Vec::new();
            let mut json = Json { indent: 4, color: screen.color, keep_undefined: false };
            json.write(&session.result, &mut text).map_err(|error| error.to_string())?;
            external::page(&String::from_utf8_lossy(&text));
        }
        "save" => {
            let file = path(needed(argument, "the name of a file")?);
            save(&session.result, &file).map_err(|error| format!("cannot save {file}: {error}"))?;
            println!("Saved in {file}");
        }
        "import" => {
            let file = path(needed(argument, "the name of a file")?);
            let transform = from_file(&file, false).map_err(message)?;
            session
                .set_transform(&dtl::values::to_json(&transform).unwrap_or_default().to_string());
            run(session, screen);
        }
        "edit" if argument == "input" => {
            let text = dtl::values::to_json(&session.input).unwrap_or_default();
            let text = external::edit(&format!("{text:#}"))?;
            session.input = crate::input::json(&text, false)?;
            describe_input(session, screen);
        }
        "edit" => {
            let text = external::edit(&session.transform_text())?;
            session.set_transform(text.trim());
            run(session, screen);
        }
        unknown => return Err(format!("there is no command .{unknown}. Try .help")),
    }
    Ok(())
}

fn needed<'a>(argument: &'a str, what: &str) -> Result<&'a str, String> {
    if argument.is_empty() {
        Err(format!("this needs {what}"))
    } else {
        Ok(argument)
    }
}

pub fn load(session: &mut Session, screen: &Screen, load: Load) -> Result<(), String> {
    session.input = load.read().map_err(|error| format!("cannot load {}: {error}", load.file))?;
    session.loaded = Some(load);
    describe_input(session, screen);
    Ok(())
}

pub fn describe_input(session: &Session, screen: &Screen) {
    let kind = match &session.input {
        Value::Array(items) => format!("array of {} items", items.len()),
        Value::Object(fields) => format!("object with {} fields", fields.len()),
        value => value.kind().to_string(),
    };
    println!("Input data: {}", screen.paint(Color::Cyan, &kind));
}

pub fn suggest(session: &Session, screen: &Screen) {
    let found = suggest::suggestions(session);
    if !found.is_empty() {
        println!("Some expressions to try with this data:\n");
        found.iter().for_each(|source| println!("  {}", screen.paint(Color::Cyan, source)));
        println!();
    }
}
