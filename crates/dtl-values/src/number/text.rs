//! Reading numbers from text, and writing them.

use super::{power_of_ten, Number, MAX_DIGITS};
use dashu_int::ops::Abs;
use dashu_int::IBig;
use std::fmt;

impl Number {
    /// Reads any number written as text, such as `-5`, `2.4e12` or `0xFF`.
    /// Spaces around it are ignored. Anything else in the text gives `None`.
    pub fn parse(text: &str) -> Option<Number> {
        let text = text.trim();
        let (negative, digits) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text.strip_prefix('+').unwrap_or(text)),
        };
        let prefix = digits.get(..2).unwrap_or("").to_ascii_lowercase();
        let (radix, digits) = match prefix.as_str() {
            "0x" => (16, &digits[2..]),
            "0o" => (8, &digits[2..]),
            "0b" => (2, &digits[2..]),
            _ => (10, digits),
        };
        Number::from_digits(negative, radix, digits)
    }

    /// Builds a number from its parts, as the parser provides them.
    pub fn from_digits(negative: bool, radix: u32, digits: &str) -> Option<Number> {
        let size = if radix == 10 { decimal(digits)? } else { whole(digits, radix, 0)? };
        Some(if negative { size.negate() } else { size })
    }

    /// The number that a double stands for when written in its shortest form,
    /// so 0.1 is exactly 0.1. Infinities and NaN are not numbers.
    pub fn from_f64(value: f64) -> Option<Number> {
        if value.is_finite() {
            Number::parse(&format!("{value:e}"))
        } else {
            None
        }
    }

    /// The nearest double.
    pub fn to_f64(&self) -> f64 {
        format!("{}e{}", self.mantissa, -self.scale).parse().unwrap_or(f64::NAN)
    }
}

/// Reads `12`, `.5`, `1.5` or any of those with an exponent.
fn decimal(text: &str) -> Option<Number> {
    let (digits, exponent) = match text.find(['e', 'E']) {
        Some(at) => (&text[..at], read_exponent(&text[at + 1..])?),
        None => (text, 0),
    };
    let Some((before, after)) = digits.split_once('.') else {
        return whole(digits, 10, -exponent);
    };
    whole(&format!("{before}{after}"), 10, after.len() as i64 - exponent)
}

/// Reads digits in any base, with `scale` of them after the decimal point.
fn whole(digits: &str, radix: u32, scale: i64) -> Option<Number> {
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
        return None;
    }
    let digits = digits.trim_start_matches('0');
    if digits.is_empty() {
        return Some(Number::zero());
    }
    // Digits far past the limit cannot matter, so do not spend time on them.
    let useful = digits.len().min(5 * MAX_DIGITS as usize);
    let (kept, dropped) = digits.split_at(useful);
    if radix != 10 && !dropped.is_empty() {
        return None;
    }
    let scale = scale - dropped.len() as i64;
    let leading = kept.len() as i64 - 1 - scale;
    if leading < -MAX_DIGITS - 1 {
        return Some(Number::zero());
    }
    if leading > 5 * MAX_DIGITS {
        return None;
    }
    // This many digits always fit, in any base up to 16.
    let mantissa = if kept.len() <= 15 {
        IBig::from(i64::from_str_radix(kept, radix).ok()?)
    } else {
        IBig::from_str_radix(kept, radix).ok()?
    };
    Number::new(mantissa, scale)
}

/// Exponents too long to store are as good as a very large one.
fn read_exponent(text: &str) -> Option<i64> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let size = digits.parse::<i64>().unwrap_or(i64::MAX).min(1 << 40);
    Some(if text.starts_with('-') { -size } else { size })
}

/// Writes every digit, and never an exponent: `0.0000001`, not `1e-7`.
impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.is_negative() { "-" } else { "" };
        let size = (&self.mantissa).abs();
        if self.scale <= 0 {
            return write!(f, "{sign}{}", size * power_of_ten(-self.scale));
        }
        let places = self.scale as usize;
        let digits = format!("{size:0>width$}", width = places + 1);
        let (before, after) = digits.split_at(digits.len() - places);
        write!(f, "{sign}{before}.{after}")
    }
}
