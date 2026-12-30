use dtl_syntax::{is_builtin, validate, Checks, Report};
use serde_json::{json, Value};

fn check(transform: Value) -> Report {
    let regex_problem = |pattern: &str, _: &str| (pattern == "(").then(|| "unclosed".to_string());
    validate(&transform, &Checks { is_known_helper: &is_builtin, regex_problem: &regex_problem })
}

#[test]
fn a_good_transform_is_valid_and_lists_its_helpers() {
    let report = check(json!({
        "out": { "names": "(: map($users '(: uc($item.name) :)') :)", "plain": "text ) (", "n": 3 }
    }));
    assert!(report.is_valid() && report.warnings.is_empty());
    assert_eq!(report.helpers.into_iter().collect::<Vec<_>>(), ["map", "uc"]);
}

#[test]
fn errors_name_the_place_in_the_transform() {
    let report = check(json!({ "out": { "list": ["(: 1 :)", "(: 1 + :)"] } }));
    assert!(!report.is_valid());
    assert_eq!(report.errors[0].path, "$.out.list[1]");
}

#[test]
fn expressions_inside_expressions_are_checked() {
    let report = check(json!("(: map($a '(: $item + :)') :)"));
    assert_eq!(report.errors[0].expression, " $item + ");
}

#[test]
fn unknown_helpers_are_only_a_warning() {
    let report = check(json!("(: mine($a) + mine($b) :)"));
    assert!(report.is_valid());
    assert_eq!(report.warnings.len(), 1);
    assert_eq!(report.warnings[0].problem, "unknown helper mine()");
}

#[test]
fn a_malformed_regex_is_an_error() {
    let report = check(json!({ "out": "(: $a =~ /(/ :)" }));
    assert!(!report.is_valid());
    assert_eq!(report.errors[0].problem.message, "invalid regex /(/: unclosed");
    assert_eq!(report.errors[0].problem.column, 9);
}

#[test]
fn validation_finds_the_old_names_of_index_and_all() {
    let transforms = serde_json::json!({
        "out": {
            "inline": "(: map($rows '(: $index & $item :)') :)",
            "inner": "(: map($rows \"(: grep($item '(: $all.0 == $item :)') :)\") :)",
            "named": "(: [map($rows 'row') reduce($rows 'row')] :)",
            "fields": "(: $index & $all & ($row -> 'other') :)",
            "new": "(: map($rows '(: @index & length(@all) :)') :)"
        },
        "row": {"at": "(: $index :)", "name": "(: $item.name :)"},
        "other": "(: $index :)"
    });
    let checks = dtl_syntax::Checks {
        is_known_helper: &|name| dtl_syntax::is_builtin(name),
        regex_problem: &|_, _| None,
    };
    let report = dtl_syntax::validate(&transforms, &checks);
    assert!(report.is_valid());
    let warnings = report.warnings.iter();
    let warnings: Vec<_> =
        warnings.map(|w| (w.path.as_str(), w.expression.trim(), w.problem.as_str())).collect();
    assert_eq!(
        warnings,
        [
            ("$.out.inline", "$index & $item", "$index is deprecated, use @index"),
            ("$.out.inner", "$all.0 == $item", "$all is deprecated, use @all"),
            ("$.row.at", "$index", "$index is deprecated, use @index"),
        ]
    );
}
