//! What the command does by itself, and where it differs from the JavaScript
//! tool on purpose.

mod support;

use support::dtl;

#[track_caller]
fn prints(args: &[&str], input: &str, expected: &str) {
    let result = dtl(args, input);
    assert_eq!((result.output.as_str(), result.code), (expected, 0), "{args:?} {}", result.errors);
}

#[track_caller]
fn fails(args: &[&str], input: &str, code: i32, message: &str) {
    let result = dtl(args, input);
    assert_eq!((result.output.as_str(), result.code), ("", code), "{args:?}");
    assert!(result.errors.contains(message), "{args:?}: {}", result.errors);
}

#[test]
fn numbers_keep_every_digit_and_keys_keep_their_order() {
    let wide = r#"{"b":12345678901234567890.123,"2":0.10,"1":1e30}"#;
    let kept = r#"{"b":12345678901234567890.123,"2":0.1,"1":1000000000000000000000000000000}"#;
    prints(&["-I", "json"], wide, &format!("{kept}\n"));
    prints(&["-I", "json", "-e", "$b + 1"], wide, "12345678901234567891.123\n");
}

#[test]
fn an_output_type_is_followed_for_standard_input_too() {
    prints(&["-O", "json"], "a b\n", "[\"a b\",\"a\",\"b\"]\n");
    prints(&[], "a b\n", "a b\n");
}

#[test]
fn the_size_after_pretty_can_be_left_out() {
    prints(&["-p", "one.csv", "-e", "[$id]"], "", "[\n    \"1\"\n]\n");
    prints(&["-p", "1", "one.csv", "-e", "[$id]"], "", "[\n \"1\"\n]\n");
}

#[test]
fn csv_has_true_and_false_and_a_row_for_each_item() {
    prints(&["-O", "csv", "-C", "id,ok", "a.json"], "", "id,ok\n1,true\n2.5,false\n");
    prints(&["-O", "csv", "-I", "json"], r#"[{"a":true,"b":[]},{"a":false}]"#, "a\ntrue\nfalse\n");
    prints(&["-O", "csv", "-I", "json"], "[]", "");
}

#[test]
fn csv_input_can_have_a_byte_order_mark_and_blank_lines() {
    let text = "\u{feff}id,name\n1,Ann\n\n2,Bob\n\n";
    prints(&["-I", "csv-objects", "-e", "$id & $name"], text, "[\"1Ann\",\"2Bob\"]\n");
}

#[test]
fn lists_inside_a_line_of_text_are_json() {
    prints(&["-e", "[1 [2 3] {('a' 1)} $zz]"], "x\n", "1 [2,3] {\"a\":1} \n");
}

#[test]
fn mistakes_are_reported_and_not_ignored() {
    fails(&["--wat", "a.json"], "", 1, "unknown option --wat");
    fails(&["-I", "bogus", "a.json"], "", 1, "-I can be auto, csv,");
    fails(&["a.json", "o.json"], "", 1, "only one input file");
    fails(&["-e"], "", 1, "-e needs a value");
    fails(&["--init", "x.js", "a.json"], "", 1, "--init loads JavaScript");
    fails(&["-n", "nope", "-f", "t.dtl", "a.json"], "", 1, "no transform named nope");
    fails(&["-I", "csv"], "a,b\n1\n", 2, "line 2: expected 2 values, found 1");
    fails(&["-I", "yaml"], "a: 1\na: 2\n", 2, "the key a is used twice");
    fails(&["-I", "json-lines"], "1\n{\n", 2, "line 2: ");
    fails(&["missing.json"], "", 2, "cannot read missing.json");
    fails(&["-e", "nope()", "a.json"], "", 1, "unknown helper nope()");
}

#[test]
fn records_before_a_bad_one_are_written_as_they_come() {
    let result = dtl(&["-I", "json-lines", "-O", "json-lines"], "1\n2\n{\n");
    assert_eq!((result.output.as_str(), result.code), ("1\n2\n", 2));
}

#[test]
fn output_goes_to_a_file_of_the_type_its_name_says() {
    let directory = std::env::temp_dir().join(format!("dtl-test-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let written = |name: &str, args: &[&str]| {
        let file = directory.join(name);
        let args = [&["-o", file.to_str().unwrap()], args].concat();
        prints(&args, "", "");
        std::fs::read_to_string(file).unwrap()
    };
    assert_eq!(written("a.csv", &["one.csv"]), "id,name\n1,Ann\n");
    assert_eq!(written("a.tsv", &["one.csv"]), "id\tname\n1\tAnn\n");
    assert_eq!(
        written("a.jsonl", &["a.tsv"]),
        "{\"a\":\"1\",\"b\":\"2\"}\n{\"a\":\"3\",\"b\":\"4\"}\n"
    );
    assert_eq!(written("a.yaml", &["one.csv"]), "id: \"1\"\nname: Ann\n\n");
    let file = directory.join("kept.json");
    std::fs::write(&file, "kept").unwrap();
    fails(&["-o", file.to_str().unwrap(), "-e", "nope()", "a.json"], "", 1, "nope");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "kept");
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn a_transform_file_can_be_checked() {
    let result = dtl(&["--validate", "t.dtl"], "");
    assert_eq!(result.code, 0);
    assert!(result.output.contains("\"errors\": []"));
}
