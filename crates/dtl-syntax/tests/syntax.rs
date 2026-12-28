//! The rules in the specification, one test each.

mod support;

use dtl_syntax::parse;
use support::render::{render, Style};

#[track_caller]
fn check(source: &str, expected: &str) {
    let tree = parse(source).unwrap_or_else(|error| panic!("{source}: {error}"));
    assert_eq!(render(&tree, Style::Grouped), expected, "{source}");
}

#[track_caller]
fn same(left: &str, right: &str) {
    let show = |source| render(&parse(source).unwrap(), Style::Grouped);
    assert_eq!(show(left), show(right), "{left}  vs  {right}");
}

#[track_caller]
fn rejects(source: &str) {
    assert!(parse(source).is_err(), "{source} should not parse");
}

#[test]
fn operators_bind_in_the_documented_order() {
    same("1 + 2 * 3 ^ 4", "1 + (2 * (3 ^ 4))");
    same("1 + 2 & 'a'", "(1 + 2) & 'a'");
    same("1 & 2 .. 3 & 4", "(1 & 2) .. (3 & 4)");
    same("1..3 == $a", "(1..3) == $a");
    same("7 > (2+3) == true", "(7 > (2+3)) == true");
    same("$a =~ /b/ && $c", "($a =~ /b/) && $c");
    same("$a || $b && $c", "$a || ($b && $c)");
    same("$a && $b || $c", "($a && $b) || $c");
    same("!$a == $b", "(!$a) == $b");
}

#[test]
fn equal_operators_read_left_to_right_except_power() {
    check("10 - 3 - 2", "((10.0 - 3.0) - 2.0)");
    check("2 ^ 3 ^ 2", "(2.0 ^ (3.0 ^ 2.0))");
}

#[test]
fn arrow_applies_to_everything_arithmetic_on_its_left() {
    same("$a + 1 -> name", "transform($a + 1 'name')");
    same("$a -> one -> two", "transform(transform($a 'one') 'two')");
    same("$a -> 'one' == 2", "($a -> 'one') == 2");
}

#[test]
fn number_literals() {
    check("2.4e12", "2400000000000.0");
    check("5E-1", "0.5");
    check("-.5", "-0.5");
    check("0xFF", "255.0");
    check("0o26", "22.0");
    check("0b101", "5.0");
    check("1..3", "(1.0 .. 3.0)");
    rejects("12abc");
    rejects("1e");
    rejects("0xZZ");
}

#[test]
fn a_sign_can_only_be_part_of_a_number() {
    rejects("-$a");
    rejects("3 * -$a");
    rejects("+$a");
    rejects("-($a)");
    check("(0-$a)", r#"(0.0 - $."a")"#);
    check("5 -$a", r#"(5.0 - $."a")"#);
}

#[test]
fn text_keeps_escaped_characters_as_they_are() {
    check(r#"'it\'s' & "\"" & `\n`"#, r#"(("it's" & "\"") & "n")"#);
    rejects("'open");
}

#[test]
fn a_slash_is_division_unless_it_starts_a_separate_regex() {
    same("20/2/5", "(20 / 2) / 5");
    same("$a/$b/$c", "$a / $b / $c");
    check("replace($a /x+/g 'y')", r#"replace<$."a" /"x+"/g "y">"#);
    check(r"/a\/b\ c/", r#"/"a/b c"/"#);
    check("[1 / 2 3 / 4]", "[(1.0 / 2.0) (3.0 / 4.0)]");
}

#[test]
fn ampersand_against_a_parenthesis_is_the_helper() {
    check("&($a 3)", r#"&<$."a" 3.0>"#);
    check("'a' & (1 + 2)", r#"("a" & (1.0 + 2.0))"#);
    check("[$a &($b $c)]", r#"[$."a" &<$."b" $."c">]"#);
}

#[test]
fn variables_and_paths() {
    check("$.", "$");
    same("$a.b", "$.a['b']");
    same("${a.b}", "$a.b");
    check("$a[$b.c]", r#"$."a".[$."b"."c"]"#);
    check("$l[-1]", r#"$."l".[-1.0]"#);
    check("$o['a.b']", r#"$."o"."a.b""#);
    check("@index", r#"@."index""#);
    check("($a -> b).c", r#"<transform<$."a" "b">>."c""#);
    check("$a-b", r#"$."a-b""#);
}

#[test]
fn a_path_can_follow_a_helper() {
    same("f($a).b.3", "(f($a)).b.3");
    same("f($a)['b c'][0]", "(f($a))['b c'][0]");
    same("length(f($a).3)", "length((f($a)).3)");
    // With a space, or with two dots, it is something else.
    same("[f($a) .3]", "[(f($a)) 0.3]");
    same("[f($a) [3]]", "[(f($a)) [3]]");
    same("f($a)..3", "(f($a))..3");
    same("f($a) / 2", "(f($a)) / 2");
}

#[test]
fn structures() {
    check("(1 2)", "pair<1.0 2.0>");
    same("(1: 2)", "(1 2)");
    same("(1 2 3)", "[1, 2, 3]");
    check("{ ('a' 1) $rest }", r#"{pair<"a" 1.0> $."rest"}"#);
    check("{$pairs}", r#"{$."pairs"}"#);
    check("[ ]", "[]");
}

#[test]
fn words_blanks_and_comments() {
    check("", "undefined");
    same("undef", "undefined");
    check("trueish($a)", r#"trueish<$."a">"#);
    check("item-${id}!", r#"(("item-" & $."id") & "!")"#);
    same("1 /* one */ + // more\n 2", "1+2");
}

#[test]
fn errors_say_where() {
    let error = parse("$a +\n  'é' ) 1").unwrap_err();
    assert_eq!((error.line, error.column, error.offset), (2, 7, 12));
    assert_eq!(error.to_string(), "unexpected ')' at line 2, column 7");
    assert_eq!(parse("1 + ").unwrap_err().message, "unexpected end of expression");
}
