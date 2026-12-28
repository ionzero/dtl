//! Interactive help. Every example in it is run when it is shown, so what it
//! says is always what DTL does.

use super::commands::COMMANDS;
use super::show::{Color, Screen};
use super::topics::{Topic, GROUPS, TOPICS};
use super::Session;
use dtl::{Helper, Value};

pub fn help(session: &Session, screen: &Screen, wanted: &str) {
    if wanted.is_empty() {
        return overview(screen);
    }
    let wanted = wanted.trim_end_matches("()").trim_end_matches('(');
    let helper = session.engine.helper(wanted);
    let is_about =
        |topic: &&Topic| topic.name == wanted || topic.words.split(' ').any(|word| word == wanted);
    let topic = TOPICS.iter().find(is_about);
    match (helper, topic) {
        (None, None) => search(session, screen, wanted),
        (helper, topic) => {
            if let Some(helper) = helper {
                show_helper(session, screen, helper);
            }
            match (helper, topic) {
                (Some(_), Some(topic)) => println!("See also: .help {}\n", topic.name),
                (_, Some(topic)) => show_topic(session, screen, topic),
                _ => {}
            }
        }
    }
}

fn overview(screen: &Screen) {
    println!("Type an expression to run it on the input. Tab completes fields and helpers.");
    println!("An empty line runs the last one again. Ctrl-C stops one that takes too long.\n");
    for command in COMMANDS.iter().filter(|command| !command.description.starts_with("The same")) {
        let usage = format!(".{} {}", command.name, command.argument);
        println!(
            "  {} {}",
            screen.paint(Color::Green, &format!("{usage:16}")),
            command.description
        );
    }
    println!("\nTopics, such as {}:\n", screen.paint(Color::Green, ".help paths"));
    for topic in &TOPICS {
        println!(
            "  {} {}",
            screen.paint(Color::Green, &format!("{:16}", topic.name)),
            topic.summary
        );
    }
    println!(
        "\nHelpers are topics too. Try {}, or .helpers for a list.\n",
        screen.paint(Color::Green, ".help map")
    );
}

pub fn helpers(session: &Session, screen: &Screen) {
    for (group, names) in GROUPS {
        println!("{}", screen.paint(Color::Bold, group));
        screen.paragraph(names, 2);
    }
    println!("{}", screen.paint(Color::Bold, "Mathematics"));
    let names = session.engine.helper_names();
    let names: Vec<_> = names.into_iter().filter(|name| name.starts_with("math.")).collect();
    screen.paragraph(&names.join(" "), 2);
    println!("\nUse .help and a name to learn more, such as .help map\n");
}

fn show_helper(session: &Session, screen: &Screen, helper: &Helper) {
    println!("\n{}\n", screen.paint(Color::Bold, helper.syntax.trim()));
    screen.paragraph(&helper.description, 2);
    if !helper.returns.is_empty() {
        println!();
        screen.paragraph(&format!("Returns: {}", helper.returns), 2);
    }
    if helper.names.len() > 1 {
        println!("\n  Also called: {}", helper.names[1..].join(" "));
    }
    if !helper.examples.is_empty() {
        println!();
        helper.examples.iter().for_each(|source| example(session, screen, &Value::Null, source));
    }
    println!();
}

fn show_topic(session: &Session, screen: &Screen, topic: &Topic) {
    println!("\n{}\n", screen.paint(Color::Bold, topic.summary));
    let mut input = Value::Null;
    for line in topic.text.lines() {
        if let Some(source) = line.strip_prefix("> ") {
            example(session, screen, &input, source);
        } else if let Some(data) = line.strip_prefix("data: ") {
            input = crate::input::json(data, true).unwrap_or_default();
            println!("  With this input:  {}", screen.short(&input));
        } else {
            println!("{line}");
        }
    }
    println!();
}

/// Shows an expression and what it gives.
fn example(session: &Session, screen: &Screen, input: &Value, source: &str) {
    let result = screen.short(&session.peek(input, source));
    let source = screen.paint(Color::Cyan, &format!("{source:44}"));
    println!("  {source} {}", screen.paint(Color::Gray, "=>").to_string() + " " + &result);
}

/// Finds helpers and topics that mention a word.
fn search(session: &Session, screen: &Screen, wanted: &str) {
    let lower = wanted.to_lowercase();
    let mentions = |texts: &[&str]| texts.iter().any(|text| text.to_lowercase().contains(&lower));
    let mut found = Vec::new();
    for topic in TOPICS.iter().filter(|topic| mentions(&[topic.name, topic.words, topic.summary])) {
        found.push((topic.name.to_string(), topic.summary.to_string()));
    }
    for name in session.engine.helper_names() {
        let Some(helper) = session.engine.helper(name) else { continue };
        let is_main_name = helper.names[0] == name;
        if is_main_name && mentions(&[name, &helper.syntax, &helper.returns, &helper.description]) {
            found.push((name.to_string(), helper.returns.clone()));
        }
    }
    if found.is_empty() {
        println!("Nothing is known about {wanted}. Try .help or .helpers\n");
        return;
    }
    println!("These mention {wanted}. Use .help and a name to learn more.\n");
    for (name, about) in found {
        let about: String = about.chars().take(58).collect();
        println!("  {} {about}", screen.paint(Color::Green, &format!("{name:16}")));
    }
    println!();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_helper_is_in_a_group() {
        let session = Session::default();
        let grouped: Vec<&str> = GROUPS.iter().flat_map(|(_, names)| names.split(' ')).collect();
        for name in session.engine.helper_names() {
            let main = &session.engine.helper(name).unwrap().names[0];
            assert!(main.starts_with("math.") || grouped.contains(&main.as_str()), "{main}");
        }
        for name in grouped {
            assert!(session.engine.helper(name).is_some(), "{name}");
        }
    }

    #[test]
    fn every_example_in_a_topic_can_be_run() {
        let session = Session::default();
        for topic in &TOPICS {
            let mut input = Value::Null;
            for line in topic.text.lines() {
                assert!(line.chars().count() <= 78, "{}: {line}", topic.name);
                if let Some(data) = line.strip_prefix("data: ") {
                    input = crate::input::json(data, true).unwrap();
                } else if let Some(source) = line.strip_prefix("> ") {
                    let transform = Value::text(format!("(: {source} :)"));
                    let result =
                        session.engine.apply(&input, &transform, None, &Default::default());
                    result.unwrap_or_else(|error| panic!("{}: {source}: {error}", topic.name));
                }
            }
        }
    }
}
