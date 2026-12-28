use dtl_values::Number;
use std::time::{Duration, Instant};

fn n(text: &str) -> Number {
    Number::parse(text).unwrap_or_else(|| panic!("{text} is a number"))
}

#[test]
fn reads_any_number_written_as_text() {
    for (text, value) in [
        ("10", "10"),
        ("-5", "-5"),
        ("+5", "5"),
        (".5", "0.5"),
        ("5.", "5"),
        (" 7 ", "7"),
        ("1e3", "1000"),
        ("2.4E12", "2400000000000"),
        ("5e-3", "0.005"),
        ("007", "7"),
        ("-0", "0"),
        ("0xff", "255"),
        ("0XFF", "255"),
        ("0o17", "15"),
        ("0b101", "5"),
        ("-0x10", "-16"),
    ] {
        assert_eq!(n(text).to_string(), value, "{text}");
    }
}

#[test]
fn refuses_text_that_is_not_entirely_a_number() {
    for text in [
        "", " ", "12abc", "1 000", "1,000", "1_000", ".", "-", "--1", "1e", "e5", "1.2.3", "0x",
        "0xg", "0b2", "Infinity", "NaN", "１２",
    ] {
        assert_eq!(Number::parse(text), None, "{text}");
    }
}

#[test]
fn stays_exact_where_doubles_do_not() {
    assert_eq!(n("0.1").add(&n("0.2")), Some(n("0.3")));
    assert_eq!(n("9007199254740993").add(&n("0")).unwrap().to_string(), "9007199254740993");
    assert_eq!(n("1.0"), n("1"));
}

#[test]
fn small_quotients_keep_their_digits() {
    assert_eq!(n("2").divide(&n("3")).unwrap().to_string(), "0.66666666666666666667");
    assert_eq!(n("1e-30").divide(&n("1")), Some(n("1e-30")));
    assert_eq!(n("1e-30").divide(&n("3")).unwrap(), n("3.3333333333333333333e-31"));
}

#[test]
fn powers() {
    assert_eq!(n("4").power(&n("0.5")), Some(n("2")));
    assert_eq!(n("2").power(&n("0.5")).unwrap().to_string(), "1.4142135623730950488");
    assert_eq!(n("-2").power(&n("3")), Some(n("-8")));
    assert_eq!(n("-2").power(&n("0.5")), None);
    assert_eq!(n("0").power(&n("-1")), None);
}

#[test]
fn writes_every_digit_without_an_exponent() {
    assert_eq!(n("1e25").to_string(), "10000000000000000000000000");
    assert_eq!(n("1e-7").to_string(), "0.0000001");
    assert_eq!(n("-1.50").to_string(), "-1.5");
}

#[test]
fn converts_to_and_from_doubles() {
    for value in [0.1, -2.5, 1e300, 5e-324, 123456789.125, 0.0] {
        assert_eq!(Number::from_f64(value).unwrap().to_f64(), value);
    }
    assert_eq!(Number::from_f64(f64::NAN), None);
    assert_eq!(Number::from_f64(f64::INFINITY), None);
}

#[test]
fn numbers_have_a_size_limit() {
    let largest = n("1e999");
    assert_eq!(largest.multiply(&n("10")), None);
    assert_eq!(Number::parse("1e1000"), None);
    assert_eq!(n("1e-1000").divide(&n("100")), Some(Number::zero()));
}

#[test]
fn no_single_calculation_takes_long() {
    let start = Instant::now();
    let (ones, tiny) = ("1".repeat(999), format!("0.{}1", "0".repeat(998)));
    assert_eq!(n("9").power(&n("9").power(&n("9")).unwrap()), None);
    assert_eq!(Number::parse(&"9".repeat(1_000_000)), None);
    assert_eq!(Number::parse(&format!("0x{}", "f".repeat(1_000_000))), None);
    assert_eq!(Number::parse("1e99999999999999999999"), None);
    n(&format!("1.{ones}")).power(&n(&format!("3000.{ones}")));
    n(&ones).power(&n(&format!("1.{ones}")));
    n(&ones).power(&n(&tiny));
    n(&format!("1{tiny}").replacen("10.", "1.", 1)).power(&n(&ones));
    n(&ones).divide(&n(&tiny));
    assert!(start.elapsed() < Duration::from_secs(2), "took {:?}", start.elapsed());
}
