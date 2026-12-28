//! Rounding, and writing whole numbers in other bases.

use super::Number;
use dashu_int::ops::Abs;

impl Number {
    /// Rounds to `places` decimals. A half rounds away from zero.
    pub fn round(&self, places: i64) -> Number {
        self.round_to(places)
    }

    /// Drops everything after the decimal point.
    pub fn truncate(&self) -> Number {
        let whole = self.remainder(&Number::from(1)).and_then(|part| self.subtract(&part));
        whole.unwrap_or_else(|| self.clone())
    }

    /// The largest whole number that is not above this one.
    pub fn floor(&self) -> Number {
        let whole = self.truncate();
        if whole > *self {
            whole.subtract(&Number::from(1)).unwrap_or(whole)
        } else {
            whole
        }
    }

    /// The smallest whole number that is not below this one.
    pub fn ceiling(&self) -> Number {
        self.negate().floor().negate()
    }

    pub fn absolute(&self) -> Number {
        if self.is_negative() {
            self.negate()
        } else {
            self.clone()
        }
    }

    /// Writes exactly `places` digits after the decimal point.
    pub fn to_fixed(&self, places: usize) -> String {
        let text = self.round_to(places as i64).to_string();
        let have = text.split_once('.').map_or(0, |(_, after)| after.len());
        let point = if have == 0 && places > 0 { "." } else { "" };
        format!("{text}{point}{}", "0".repeat(places - have))
    }

    /// Writes the size of a whole number in base 2 to 36, without its sign.
    pub fn in_base(&self, base: u8) -> Option<String> {
        let whole = if self.is_whole() { self.mantissa_at(0).abs() } else { return None };
        Some(whole.in_radix(base).to_string())
    }
}
