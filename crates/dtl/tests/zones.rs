//! Time zones. The answers in `corpus/zones.json` came from Python.
//! Offsets are whole minutes, so a few before about 1935 are rounded.

mod support;

use dtl::values::{from_json, Kind};
use dtl::{Engine, Error, Helper, Options, Value};
use serde_json::{json, Value as Json};
use support::show;

fn run(engine: &Engine, source: &str, options: &Options) -> Json {
    let transform = Value::text(format!("(: {source} :)"));
    show(&engine.apply(&from_json(json!({})), &transform, None, options).unwrap())
}

#[track_caller]
fn check(source: &str, expected: Json) {
    // 2026-12-25T00:00:00Z
    let options = Options {
        timezone: Some("America/Denver"),
        clock: &|| 1_798_156_800_000,
        ..Options::default()
    };
    assert_eq!(run(&Engine::new(), source, &options), expected, "{source}");
}

const JULY: &str = "'2026-07-01T12:00:00Z'";

#[test]
fn offsets_and_local_times_match_python() {
    let engine = Engine::new();
    let cases: Vec<(String, i64, i64, String)> =
        serde_json::from_str(include_str!("corpus/zones.json")).unwrap();
    for (zone, time, offset, shown) in cases {
        let options = Options { timezone: Some(&zone), ..Options::default() };
        let source = format!("[tz_offset('{zone}' $t) strftime('%F %T' $t)]")
            .replace("$t", &format!("num('{time}')"));
        assert_eq!(run(&engine, &source, &options), json!([offset, shown]), "{zone} {time}");
    }
}

#[test]
fn the_offset_is_for_now_unless_a_time_is_given() {
    check("tz_offset('America/Denver')", json!(-420));
    check(&format!("tz_offset('America/Denver' {JULY})"), json!(-360));
    check("tz_offset('America/Denver' $missing)", json!("undefined"));
    check("tz_offset('UTC')", json!(0));
}

#[test]
fn an_unknown_zone_is_undefined_and_fne_chooses_what_to_use_instead() {
    check("tz_offset('America/Dever')", json!("undefined"));
    check("tz_offset('../../etc/passwd')", json!("undefined"));
    check("tz_offset($missing)", json!("undefined"));
    check("fne(tz_offset('Nowhere'), -420)", json!(-420));
    check("fne(tz_offset('Europe/London') 60)", json!(0));
    check("strftime('%H' now() tz_offset('Nowhere'))", json!("undefined"));
    check("strftime('%H' now() $missing)", json!("undefined"));
    check("strftime('%H %z' now() fne(tz_offset('Nowhere') 60))", json!("01 +0100"));
}

#[test]
fn dates_without_a_zone_use_the_default_one() {
    check("@timezone", json!("America/Denver"));
    check("strftime('%F %T %z' now())", json!("2026-12-24 17:00:00 -0700"));
    check("strftime('%F %T %z' 'now')", json!("2026-12-24 17:00:00 -0700"));
    check(&format!("strftime('%T %z' {JULY})"), json!("06:00:00 -0600"));
    check("strftime('%F %T %z' [2026 7 1 9])", json!("2026-07-01 09:00:00 -0600"));
    check("strftime('%F %T %z' '2026-07-01T09:00:00')", json!("2026-07-01 09:00:00 -0600"));
    // Either side of the clocks going forward, at 2:00 on 8 March.
    check("strftime('%T %z' [2026 3 8 1 59])", json!("01:59:00 -0700"));
    check("strftime('%T %z' [2026 3 8 3 0])", json!("03:00:00 -0600"));
}

#[test]
fn the_zone_can_be_set_on_the_engine_and_for_one_run() {
    let mut engine = Engine::new();
    engine.set_timezone("Asia/Tokyo").unwrap();
    let source = "@timezone & strftime(' %z' 0)";
    assert_eq!(run(&engine, source, &Options::default()), json!("Asia/Tokyo +0900"));
    let options = Options { timezone: Some("Asia/Kolkata"), ..Options::default() };
    assert_eq!(run(&engine, source, &options), json!("Asia/Kolkata +0530"));
}

#[test]
fn a_host_that_chooses_an_unknown_zone_is_told_at_once() {
    let unknown = Error::UnknownTimezone("America/Dever".into());
    assert_eq!(Engine::new().set_timezone("America/Dever"), Err(unknown.clone()));
    let options = Options { timezone: Some("America/Dever"), ..Options::default() };
    let result = Engine::new().apply(&Value::from(1), &Value::text("(: 1 :)"), None, &options);
    assert_eq!(result.unwrap_err(), unknown);
}

#[test]
fn a_host_can_replace_tz_offset_and_the_default_zone_follows() {
    let mut engine = Engine::new();
    engine.register(Helper::new(&["tz_offset"]).on(Kind::Text, |_, args| {
        Ok(match &args[0] {
            Value::Text(name) if &**name == "Mars/Olympus" => Value::from(37),
            _ => Value::Undefined,
        })
    }));
    engine.set_timezone("Mars/Olympus").unwrap();
    assert_eq!(run(&engine, "strftime('%T %z' 0)", &Options::default()), json!("00:37:00 +0037"));
    assert!(engine.set_timezone("America/Denver").is_err());
}
