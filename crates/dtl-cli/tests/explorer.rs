//! `dtlr`, following lines from its input as if they were typed.

mod support;

use support::{run, Outcome};

/// Every line ends with Enter.
fn typed(lines: &[&str]) -> String {
    lines.iter().map(|line| format!("{line}\n")).collect()
}

fn dtlr(args: &[&str], lines: &[&str]) -> Outcome {
    run(env!("CARGO_BIN_EXE_dtlr"), args, &typed(lines), &[])
}

#[track_caller]
fn says(args: &[&str], lines: &[&str], expected: &str) {
    let result = dtlr(&[&["-s"], args].concat(), lines);
    assert_eq!(result.output.trim(), expected.trim(), "{lines:?} {}", result.errors);
}

#[test]
fn runs_expressions_on_the_data() {
    says(&[], &["$customer.name & ', ' & $customer.address.city"], "\"Ada Lovelace, London\"");
    says(&[], &["reduce($items '(: $memo + $item.price * $item.quantity :)' 0)"], "62");
    says(&["o.json"], &["$b + 1", "$zz"], "Input data: object with 6 fields\n2\nundefined");
    // An empty line runs the last expression again, on the new input.
    let again = ["length($.)", ".load a.json", ""];
    says(&[], &again, "5\nInput data: array of 2 items\n2");
}

#[test]
fn an_expression_can_have_several_lines() {
    says(&[], &["[1", "2]", "3"], "[\n    1,\n    2\n]\n3");
    // An empty line ends one that is never finished.
    let result = dtlr(&["-s"], &["(1 +", "", "5"]);
    assert!(result.output.contains("^ unexpected"), "{}", result.output);
    assert!(result.output.ends_with("5\n"));
}

#[test]
fn mistakes_are_pointed_at() {
    says(&[], &["$a ) 1"], "   $a ) 1 \n      ^ unexpected ')'");
    says(&[], &["lenght(1)"], "unknown helper lenght()\nDid you mean length()?");
    says(&[], &[".nope"], "there is no command .nope. Try .help");
}

#[test]
fn loads_every_type_of_file() {
    let loaded = "Input data: array of 2 items";
    for (args, first) in [
        (&["a.csv"][..], "\"object\""),
        (&["-a", "a.csv"], "\"array\""),
        (&["a.tsv"], "\"object\""),
        (&["-I", "csv", "one.csv"], "\"array\""),
    ] {
        let count = if first == "\"array\"" && args[0] == "-a" { "3" } else { "2" };
        says(args, &["typeof($.0)"], &format!("Input data: array of {count} items\n{first}"));
    }
    says(&["a.jsonl"], &["$.1.a"], "Input data: array of 3 items\n[\n    2,\n    3\n]");
    says(&["one.csv"], &["length($.)"], "Input data: array of 1 items\n1");
    says(&[], &[".loada o.json", "$.0.b"], "Input data: array of 1 items\n1");
    says(&["a.json"], &[], loaded);
    assert_eq!(dtlr(&["missing.json"], &[]).code, 2);
}

#[test]
fn a_result_can_become_the_input() {
    says(
        &["o.json"],
        &[".use $a", "$.1"],
        "Input data: object with 6 fields\nInput data: array of 3 items\n2",
    );
    says(
        &[],
        &["1..3", ".use", "$.2"],
        "[\n    1,\n    2,\n    3\n]\nInput data: array of 3 items\n3",
    );
}

#[test]
fn imported_transforms_can_be_used_by_name() {
    let result = dtlr(&["-s", "a.json"], &[".import t.dtl", "$.0 -> one", "$.1 -> one"]);
    assert!(result.output.ends_with("]\n1\n2.5\n"), "{}", result.output);
    says(&[], &["{\"out\": \"(: 1 -> 'x' :)\", \"x\": \"(: $. + 1 :)\"}", "5 -> 'x'"], "2\n6");
}

#[test]
fn the_shape_of_data_says_what_is_in_it() {
    let expected = "Input data: array of 2 items
array of 2
  id     number  1
  name   string  \"Ann, \\\"A\\\"\"
  tags   array of 2, in 1 of 2
    each: string  \"x\"
  ok     boolean  true
  n      null, in 1 of 2
  addr   object, in 1 of 2
    city  string  \"Rome\"
  extra  string, in 1 of 2  \"line\\nbreak\"";
    says(&["a.json"], &[".shape"], expected);
    says(&[], &[".shape 1..3"], "array of 3\n  each: number  1");
}

#[test]
fn help_explains_helpers_and_topics_and_searches() {
    let help = |line: &str| dtlr(&["-s"], &[line]).output;
    assert!(help(".help").contains(".load file"));
    assert!(help(".help map").contains("map([1 2 3] '(: $item * 10 :)')"));
    assert!(help(".help map").contains("=> [10,20,30]"));
    assert!(help(".help diff").contains("Also called:"));
    assert!(help(".help +").contains("+ never joins text"));
    assert!(help(".help &").contains("See also: .help operators"));
    assert!(help(".help timezone").contains("tz_offset("));
    assert!(help(".help json").contains("to_json"));
    assert!(help(".help xyzzy").contains("Nothing is known about xyzzy"));
    assert!(help(".helpers").contains("math.sin"));
}

#[test]
#[cfg(unix)]
fn edits_views_and_saves_with_other_programs() {
    let file = std::env::temp_dir().join(format!("dtlr-test-{}.csv", std::process::id()));
    let save = format!(".save {}", file.display());
    let lines = ["1 + 1", ".edit", ".view", ".edit input", "$.", "[{('a' 1)}]", &save, ".t"];
    let edit = [
        ("VISUAL", "f() { sed s/1/5/ \"$1\" > \"$1.x\" && mv \"$1.x\" \"$1\"; }; f"),
        ("PAGER", "sed s/^/paged/"),
    ];
    let result = run(env!("CARGO_BIN_EXE_dtlr"), &["-s"], &typed(&lines), &edit);
    assert!(result.output.starts_with("2\n6\npaged6\nInput data: object"), "{}", result.output);
    assert!(result.output.ends_with("[{('a' 1)}]\n"), "{}", result.output);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "a\n1\n");
    std::fs::remove_file(file).unwrap();
}

#[test]
fn the_welcome_suggests_things_that_work() {
    let result = dtlr(&["a.json"], &[]);
    let suggested: Vec<&str> =
        result.output.lines().filter_map(|line| line.strip_prefix("  ")).collect();
    assert!(suggested.len() >= 3, "{}", result.output);
    for expression in suggested {
        let output = dtlr(&["-s", "a.json"], &[expression]).output;
        assert!(!output.contains("undefined") && !output.contains('^'), "{expression}: {output}");
    }
}

#[test]
fn loads_databases() {
    let folder = std::env::temp_dir().join(format!("dtlr-sqlite-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("x.db");
    let connection = rusqlite::Connection::open(&file).unwrap();
    connection
        .execute_batch("CREATE TABLE a (n); INSERT INTO a VALUES (1), (2); CREATE TABLE b (t)")
        .unwrap();
    // Windows cannot remove a file that is open.
    drop(connection);
    let file = file.to_str().unwrap();
    let all = "Input data: object with 2 fields";
    says(&[file], &["length($a)", "length($b)"], &format!("{all}\n2\n0"));
    says(&[], &[&format!(".load {file}"), "$a.1.n"], &format!("{all}\n2"));
    let two = "Input data: array of 2 items";
    says(&["-t", "a", file], &["$.1.n"], &format!("{two}\n2"));
    says(&["-q", "SELECT n * 2 AS m FROM a", file], &["$.1.m"], &format!("{two}\n4"));
    assert_eq!(dtlr(&["-t", "nope", file], &[]).code, 2);
    assert_eq!(dtlr(&["-t", "a"], &[]).code, 1);
    let result = dtlr(&["-s"], &[&format!(".save {file}")]);
    assert!(result.output.contains("use the dtl command"), "{}", result.output);
    std::fs::remove_dir_all(folder).unwrap();
}
