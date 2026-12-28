//! `now()`, `strftime()` and `tz_offset()`.

use super::args::{arg, optional, text_or_undefined};
use super::calendar::{Date, DAY};
use super::Helper;
use crate::run::Context;
use crate::Error;
use dtl_values::{Kind, Value};
use jiff::tz::TimeZone;
use jiff::Timestamp;
use std::sync::Arc;

pub fn helpers() -> Vec<Helper> {
    vec![
        Helper::new(&["now"]).on_any(|context, args| {
            let now = (context.run.options.clock)();
            Ok(Value::from(if args[0].is_true() { now.div_euclid(1000) } else { now }))
        }),
        Helper::new(&["strftime"]).on(Kind::Text, strftime),
        Helper::new(&["tz_offset"]).on(Kind::Text, tz_offset),
    ]
}

/// `strftime(format time [offset])`
fn strftime(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let format = context.text(&args[0])?.unwrap_or_default();
    let given = match offset_argument(args, 2) {
        Offset::Default => None,
        Offset::Given(offset) => Some(offset),
        Offset::Unknown => return Ok(Value::Undefined),
    };
    let Some(time) = read_time(context, &arg(args, 1), given)? else {
        return Ok(Value::Undefined);
    };
    let offset = match given {
        Some(offset) => Some(offset),
        None => context.default_offset(time)?,
    };
    Ok(text_or_undefined(offset.map(|offset| Date::at(time, offset).format(&format))))
}

/// Reads a time: milliseconds since 1970, `now`, an ISO 8601 date, a list such
/// as `[2012 7 1 2 30]`, or an object with `year`, `month` and so on.
///
/// A date that does not give its own zone is in the default zone. If the helper
/// was given an offset to show it in, the date is in UTC, as in DTL 6.0.
fn read_time(context: &Context, time: &Value, offset: Option<i64>) -> Result<Option<i64>, Error> {
    let part = |value: Option<Value>| match value {
        Some(value) if !value.is_missing() => context.whole(&value).map(Some),
        _ => Ok(None),
    };
    let parts: Vec<Option<Option<i64>>> = match time {
        Value::Text(text) if &**text == "now" => return Ok(Some((context.run.options.clock)())),
        Value::Text(text) => match read_iso(text) {
            Some((time, true)) => return Ok(Some(time)),
            Some((time, false)) => return from_local(context, time, offset),
            None => return whole_time(context, time),
        },
        Value::Array(parts) => (0..7).map(|at| part(parts.get(at))).collect::<Result<_, _>>()?,
        Value::Object(parts) => {
            ["year", "month", "day", "hour", "minutes", "seconds", "milliseconds"]
                .map(|name| part(parts.get(name)))
                .into_iter()
                .collect::<Result<_, _>>()?
        }
        other => return whole_time(context, other),
    };
    // The year is required, and a part that is not a number spoils the date.
    let Some(Some(year)) = parts[0] else { return Ok(None) };
    let rest = parts[1..].iter().map(|part| part.map_or(Some(None), |p| p.map(Some)));
    let Some(rest) = rest.collect::<Option<Vec<_>>>() else { return Ok(None) };
    let get = |at: usize, default| rest[at].unwrap_or(default);
    let date = [year, get(0, 1), get(1, 1)];
    let time = [get(2, 0), get(3, 0), get(4, 0), get(5, 0)];
    let Some(time) = Date::to_time(date, time) else { return Ok(None) };
    from_local(context, time, offset)
}

fn whole_time(context: &Context, time: &Value) -> Result<Option<i64>, Error> {
    Ok(context.whole(time)?.filter(|time| time.abs() <= 100_000_000 * DAY))
}

/// Turns a time read from a clock on the wall into a moment. The offset depends
/// on the moment, so a first guess finds the offset and a second uses it.
fn from_local(context: &Context, wall: i64, offset: Option<i64>) -> Result<Option<i64>, Error> {
    if offset.is_some() {
        return Ok(Some(wall));
    }
    let Some(guess) = context.default_offset(wall)? else { return Ok(None) };
    let offset = context.default_offset(wall - guess * 60_000)?;
    Ok(offset.map(|offset| wall - offset * 60_000))
}

/// Reads `2012-07-01T02:01:22.222+00:00`. Everything after the date is
/// optional. Also says whether it gave a zone, and so is an exact moment.
fn read_iso(text: &str) -> Option<(i64, bool)> {
    let (date, time) = text.split_once('T').unwrap_or((text, "00:00"));
    let zone_at = time.find(['Z', '+', '-']).unwrap_or(time.len());
    let (time, zone) = time.split_at(zone_at);
    let offset = if zone.is_empty() { 0 } else { read_offset(&Value::Text(Arc::from(zone)))? };
    let (time, fraction) = time.split_once('.').unwrap_or((time, "0"));
    let number = |text: &str, length| {
        let valid = text.len() == length && text.bytes().all(|b| b.is_ascii_digit());
        valid.then(|| text.parse::<i64>().ok()).flatten()
    };
    let mut parts = date.splitn(3, '-');
    let date = [number(parts.next()?, 4)?, number(parts.next()?, 2)?, number(parts.next()?, 2)?];
    let mut parts = time.splitn(3, ':');
    let (hour, minute) = (number(parts.next()?, 2)?, number(parts.next()?, 2)?);
    let second = parts.next().map_or(Some(0), |second| number(second, 2))?;
    let milliseconds: String = fraction.chars().chain("000".chars()).take(3).collect();
    let time = [hour, minute, second, number(&milliseconds, 3)?];
    let in_range = (1..=12).contains(&date[1]) && (1..=31).contains(&date[2]) && hour < 25;
    in_range
        .then(|| Date::to_time(date, time))
        .flatten()
        .map(|time| (time - offset * 60_000, !zone.is_empty()))
}

// ---- Time zones ----
//
// `tz_offset()` is the only place that looks one up, so a host that replaces it decides
// what every zone name means.

/// `tz_offset(zone [time])`: how many minutes ahead of UTC a zone is.
fn tz_offset(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let name = context.text(&args[0])?.unwrap_or_default();
    let time = match args.get(1) {
        None => Some((context.run.options.clock)()),
        Some(time) => read_time(context, time, None)?,
    };
    let Some(time) = time else {
        return Ok(Value::Undefined);
    };
    let offset = match &context.run.engine.zone_lookup {
        _ if &*name == "UTC" => Some(0),
        Some(look_up) => look_up(&name, time),
        None => TimeZone::get(&name).ok().map(|zone| offset_at(&zone, time)),
    };
    Ok(offset.map_or(Value::Undefined, Value::from))
}

/// To the nearest minute. Some zones had odd seconds before about 1900.
fn offset_at(zone: &TimeZone, time: i64) -> i64 {
    // Beyond the years jiff knows, the nearest rules it has are used.
    let nearest = if time < 0 { Timestamp::MIN } else { Timestamp::MAX };
    let time = Timestamp::from_millisecond(time).unwrap_or(nearest);
    (f64::from(zone.to_offset(time).seconds()) / 60.0).round() as i64
}

/// Reads `+0100`, `-06:00` or a number of minutes.
fn read_offset(zone: &Value) -> Option<i64> {
    let zone = match zone {
        Value::Number(minutes) => return minutes.to_i64().filter(|m| m.abs() < 24 * 60),
        Value::Text(zone) if &**zone == "Z" => return Some(0),
        Value::Text(zone) => zone.replacen(':', "", 1),
        _ => return None,
    };
    let sign = if zone.starts_with('-') { -1 } else { 1 };
    let digits = zone.strip_prefix(['+', '-'])?;
    if digits.len() != 4 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (hours, minutes): (i64, i64) = (digits[..2].parse().ok()?, digits[2..].parse().ok()?);
    (hours < 24 && minutes < 60).then_some(sign * (hours * 60 + minutes))
}

impl Context<'_> {
    /// How many minutes ahead of UTC the default zone is at a time.
    pub(crate) fn default_offset(&self, time: i64) -> Result<Option<i64>, Error> {
        let engine = self.run.engine;
        let look_up = |name: &str| -> Result<Option<i64>, Error> {
            let args = vec![Value::text(name), Value::from(time)];
            Ok(read_offset(&self.call_with_values("tz_offset", args)?))
        };
        if let Some(name) = self.run.timezone() {
            return look_up(name);
        }
        let known = engine.server_zone.iana_name().map(look_up).transpose()?.flatten();
        Ok(Some(known.unwrap_or_else(|| offset_at(&engine.server_zone, time))))
    }

    /// The name of the default zone, which is not known for every server.
    pub(crate) fn default_zone(&self) -> Value {
        let server = self.run.engine.server_zone.iana_name();
        text_or_undefined(self.run.timezone().or(server))
    }
}

/// An offset argument of a helper.
enum Offset {
    /// There is no such argument, so the default zone applies.
    Default,
    Given(i64),
    /// It is missing or cannot be used, so there is no right answer.
    Unknown,
}

fn offset_argument(args: &[Value], index: usize) -> Offset {
    match (args.get(index), optional(args, index).and_then(read_offset)) {
        (None, _) => Offset::Default,
        (Some(_), Some(offset)) => Offset::Given(offset),
        (Some(_), None) => Offset::Unknown,
    }
}
