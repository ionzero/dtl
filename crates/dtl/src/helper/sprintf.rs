//! `sprintf()`, with the formats of C.

use crate::run::Context;
use crate::Error;
use dtl_values::{Number, Value};
use std::iter::Peekable;
use std::str::Chars;

/// Keeps a width such as `%999999999d` from filling memory.
const MAX_WIDTH: usize = 10_000;

#[derive(Default)]
struct Spec {
    left: bool,
    zero: bool,
    plus: bool,
    space: bool,
    alternate: bool,
    width: usize,
    precision: Option<usize>,
}

/// Gives `None` if a value cannot be used as its format asks.
pub fn sprintf(context: &Context, format: &str, values: &[Value]) -> Result<Option<String>, Error> {
    let (mut out, mut tally) = (String::new(), context.run.tally_text());
    let mut chars = format.chars().peekable();
    let mut next = 0;
    let mut take = || {
        next += 1;
        values.get(next - 1).cloned().unwrap_or_default()
    };
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        // `%2$s` asks for the second value.
        let position = read_position(&mut chars);
        let mut size = |chars: &mut Peekable<Chars>| -> Result<Option<i64>, Error> {
            if chars.next_if_eq(&'*').is_some() {
                context.whole(&take())
            } else {
                Ok(digits(chars))
            }
        };
        let mut spec = read_flags(&mut chars);
        let width = size(&mut chars)?.unwrap_or(0);
        spec.left |= width < 0;
        spec.width = width.unsigned_abs() as usize;
        if chars.next_if_eq(&'.').is_some() {
            spec.precision = Some(size(&mut chars)?.unwrap_or(0).max(0) as usize);
        }
        if spec.width.max(spec.precision.unwrap_or(0)) > MAX_WIDTH {
            return Ok(None);
        }
        // Sizes such as `l` matter in C, but not here.
        while chars.next_if(|c| "hlLzjtq".contains(*c)).is_some() {}
        let Some(kind) = chars.next() else { break };
        if kind == '%' {
            out.push('%');
            continue;
        }
        let value = match position {
            Some(position) => values.get(position - 1).cloned().unwrap_or_default(),
            None => take(),
        };
        let Some(text) = spec.write(context, kind, &value)? else { return Ok(None) };
        tally.add(text.len())?;
        out.push_str(&text);
    }
    Ok(Some(out))
}

fn digits(chars: &mut Peekable<Chars>) -> Option<i64> {
    let mut text = String::new();
    while let Some(digit) = chars.next_if(char::is_ascii_digit) {
        text.push(digit);
    }
    (!text.is_empty()).then(|| text.parse().unwrap_or(i64::from(i32::MAX)))
}

fn read_position(chars: &mut Peekable<Chars>) -> Option<usize> {
    let mut ahead = chars.clone();
    let position = digits(&mut ahead).filter(|position| *position > 0)?;
    ahead.next_if_eq(&'$')?;
    *chars = ahead;
    Some(position as usize)
}

fn read_flags(chars: &mut Peekable<Chars>) -> Spec {
    let mut spec = Spec::default();
    while let Some(flag) = chars.next_if(|c| "-0+ #".contains(*c)) {
        match flag {
            '-' => spec.left = true,
            '0' => spec.zero = true,
            '+' => spec.plus = true,
            ' ' => spec.space = true,
            _ => spec.alternate = true,
        }
    }
    spec
}

impl Spec {
    fn write(&self, context: &Context, kind: char, value: &Value) -> Result<Option<String>, Error> {
        if value.is_missing() {
            return Ok(Some(self.pad("", "")));
        }
        if matches!(kind, 's' | 'S') {
            let text = context.text(value)?;
            let keep = self.precision.unwrap_or(usize::MAX);
            return Ok(text.map(|text| self.pad("", &text.chars().take(keep).collect::<String>())));
        }
        if let ('c', Value::Text(text)) = (kind, value) {
            return Ok(Some(self.pad("", &text.chars().take(1).collect::<String>())));
        }
        let Some(number) = context.number(value)? else { return Ok(None) };
        let size = number.absolute();
        let body = match kind {
            'd' | 'i' | 'D' | 'u' | 'U' => self.whole(&size, 10),
            'x' | 'X' => self.whole(&size, 16),
            'o' | 'O' => self.whole(&size, 8),
            'b' | 'B' => self.whole(&size, 2),
            'f' | 'F' => size.to_fixed(self.precision.unwrap_or(6)),
            'e' | 'E' => exponential(&size, self.precision.unwrap_or(6)),
            'g' | 'G' => self.shortest(&size),
            'c' => {
                let code = size.to_i64().and_then(|code| char::from_u32(code as u32));
                return Ok(code.map(|c| self.pad("", c.encode_utf8(&mut [0; 4]))));
            }
            _ => return Ok(None),
        };
        let sign = match () {
            _ if number.is_negative() => "-",
            _ if self.plus => "+",
            _ if self.space => " ",
            _ => "",
        };
        let base = match kind {
            'x' | 'X' if self.alternate => "0x",
            'o' | 'O' if self.alternate => "0",
            'b' | 'B' if self.alternate => "0b",
            _ => "",
        };
        let text = self.pad(&format!("{sign}{base}"), &body);
        Ok(Some(if kind.is_ascii_uppercase() { text.to_uppercase() } else { text }))
    }

    fn whole(&self, size: &Number, base: u8) -> String {
        let digits = size.truncate().in_base(base).unwrap_or_default();
        format!("{digits:0>width$}", width = self.precision.unwrap_or(0))
    }

    /// `%g`: whichever of `%f` and `%e` suits the size of the number.
    fn shortest(&self, size: &Number) -> String {
        let precision = self.precision.unwrap_or(6).max(1);
        let scientific = exponential(size, precision - 1);
        let exponent: i64 = scientific.rsplit('e').next().and_then(|e| e.parse().ok()).unwrap_or(0);
        let trim = |text: &str| match text.contains('.') && !self.alternate {
            true => text.trim_end_matches('0').trim_end_matches('.').to_string(),
            false => text.to_string(),
        };
        if exponent < -4 || exponent >= precision as i64 {
            let (digits, power) = scientific.split_once('e').unwrap_or((&scientific, "+00"));
            return format!("{}e{power}", trim(digits));
        }
        trim(&size.to_fixed((precision as i64 - 1 - exponent) as usize))
    }

    /// Pads to the width. Zeros go between the sign and the digits.
    fn pad(&self, sign: &str, body: &str) -> String {
        let missing = self.width.saturating_sub(sign.chars().count() + body.chars().count());
        match () {
            _ if self.left => format!("{sign}{body}{}", " ".repeat(missing)),
            _ if self.zero => format!("{sign}{}{body}", "0".repeat(missing)),
            _ => format!("{}{sign}{body}", " ".repeat(missing)),
        }
    }
}

fn exponential(size: &Number, precision: usize) -> String {
    let text = format!("{:.precision$e}", size.to_f64());
    let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
    let (sign, power) = power.strip_prefix('-').map_or(('+', power), |power| ('-', power));
    format!("{digits}e{sign}{power:0>2}")
}
