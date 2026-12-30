//! The output with several threads is the output with one.

mod support;

use support::dtl;

#[track_caller]
fn is_the_same_with_threads(args: &[&str], input: &str) {
    let expected = dtl(args, input);
    for threads in [&["-j", "4", "--batch-size", "7"][..], &["--threads=2"], &["-j", "auto"]] {
        let result = dtl(&[args, threads].concat(), input);
        let same = (&result.output, &result.errors, result.code)
            == (&expected.output, &expected.errors, expected.code);
        assert!(same, "{args:?} {threads:?}: {} {}", result.code, result.errors);
    }
}

fn lines(line: impl Fn(usize) -> String) -> String {
    (0..2_500).map(line).collect()
}

#[test]
fn threads_do_not_change_the_output() {
    let json = &lines(|at| format!("{{\"id\":{at},\"tags\":[{at},\"x\"]}}\n\n"));
    let csv = &format!("id,tags\n{}", lines(|at| format!("{at},\"a\nb{at}\"\n")));
    let list = &format!("[{}{{}}]", lines(|at| format!("{{\"id\":{at}}},")));
    let text = &lines(|at| format!("{at} b  c\n"));
    for output in ["json", "json-lines", "unix", "csv", "csv -C id,tags", "yaml"] {
        let output: Vec<_> = ["-O"].into_iter().chain(output.split(' ')).collect();
        for transform in ["$.", "?($id % 2 $. $nothing)", "[$id $0 $1]"] {
            let args = [&["-e", transform], &output[..]].concat();
            is_the_same_with_threads(&[&args, &["-I", "json-lines"][..]].concat(), json);
            is_the_same_with_threads(&[&args, &["-I", "csv-objects"][..]].concat(), csv);
            is_the_same_with_threads(&[&args, &["-I", "unix"][..]].concat(), text);
            for mode in [&["-a"][..], &["-m", "line"], &["-m", "all"]] {
                is_the_same_with_threads(&[&args, mode, &["-I", "json"]].concat(), list);
            }
        }
    }
    is_the_same_with_threads(&["-a", "-I", "json"], "[]");
    is_the_same_with_threads(&["-a", "-I", "json"], "{\"a\":1}");
    is_the_same_with_threads(&["-I", "json-lines"], "");
}

#[test]
fn threads_do_not_change_the_mistakes() {
    let input = &lines(|at| if at == 1_234 { "{bad\n".into() } else { format!("{at}\n") });
    let args = ["-I", "json-lines", "-O", "json-lines"];
    is_the_same_with_threads(&args, input);
    let result = dtl(&[&args[..], &["-j", "3"]].concat(), input);
    assert_eq!((result.output.lines().count(), result.code), (1_234, 2));
    is_the_same_with_threads(&["-e", "?($0 == '1700' nope() $0)"], &lines(|at| format!("{at}\n")));
}

#[test]
fn numbers_of_threads_are_checked() {
    for (args, message) in [
        (&["-j", "0"][..], "-j can be auto, or a number from 1 to 1000, not 0"),
        (&["-j", "many"], "not many"),
        (&["-j", "2", "--batch-size", "0"], "1 or more"),
        (&["--batch-size", "5"], "say how many with --threads"),
    ] {
        let result = dtl(args, "");
        assert_eq!(result.code, 1);
        assert!(result.errors.contains(message), "{}", result.errors);
    }
}

/// Four rows are fewer than a batch, but the lists inside them are long.
#[test]
fn lists_inside_records_do_not_change_either() {
    let items: Vec<String> = (0..300).map(|at| format!("{{\"id\":{at}}}")).collect();
    let row = format!("{{\"items\":[{}]}}\n", items.join(","));
    let input = row.repeat(4);
    let double = "map($items '(: $item.id * 2 + @index :)')";
    is_the_same_with_threads(&["-I", "json-lines", "-e", double], &input);
    is_the_same_with_threads(&["-I", "json", "-e", double], &row);
    let mistake =
        "map($items '(: ?($item.id == 250 nope() ?($item.id == 100 1 =~ regex(`(`) 1)) :)')";
    is_the_same_with_threads(&["-I", "json", "-e", mistake], &row);
}

#[test]
fn old_names_give_one_warning_on_standard_error() {
    let input = &lines(|at| format!("[{at}]\n"));
    let args = ["-I", "json-lines", "-O", "json-lines", "-e", "map($. '(: $index :)')"];
    for threads in [&["-j", "1"][..], &["-j", "4", "--batch-size", "10"]] {
        let result = dtl(&[&args[..], threads].concat(), input);
        assert_eq!((result.output, result.code), ("[0]\n".repeat(2_500), 0));
        let warning = "dtl: warning: $index is deprecated, use @index: (: $index :)\n";
        assert_eq!(result.errors, warning);
    }
}
