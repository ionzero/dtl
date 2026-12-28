//! DTL's only number type: an exact decimal.
//!
//! Adding, subtracting and multiplying are exact. Division and powers can go
//! on for ever, so they stop as described in [`Number::rounded_result`].

mod divide;
mod power;
mod round;
mod text;

use dashu_int::ops::Abs;
use dashu_int::{IBig, UBig};
use std::cmp::Ordering;

/// The most digits a number may have before its decimal point, and after it.
///
/// Larger results are `undefined`, and longer fractions are rounded. Without a
/// limit, a short expression such as `9 ^ 9 ^ 9` could exhaust memory.
pub const MAX_DIGITS: i64 = 1_000;

/// How precise a result is when its digits could go on for ever: this many
/// decimal places or this many significant digits, whichever keeps more.
const RESULT_DIGITS: i64 = 20;

/// The value `mantissa / 10^scale`. The mantissa never ends in a zero, so equal
/// numbers always have equal fields.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Number {
    mantissa: IBig,
    scale: i64,
}

impl Number {
    pub fn zero() -> Self {
        Number { mantissa: IBig::ZERO, scale: 0 }
    }

    /// Tidies a result, or gives `None` if it is too large to be a number.
    fn new(mantissa: IBig, scale: i64) -> Option<Self> {
        let mut number = Number { mantissa, scale };
        number.remove_trailing_zeros();
        if number.is_zero() {
            return Some(Number::zero());
        }
        if number.exponent() >= MAX_DIGITS {
            return None;
        }
        Some(if number.scale > MAX_DIGITS { number.round_to(MAX_DIGITS) } else { number })
    }

    fn remove_trailing_zeros(&mut self) {
        // Nearly all numbers are this small, and then the processor can do it.
        if let Ok(mut small) = i64::try_from(&self.mantissa) {
            while small != 0 && small % 10 == 0 {
                small /= 10;
                self.scale -= 1;
            }
            self.mantissa = small.into();
            return;
        }
        let ten = IBig::from(10);
        while !self.mantissa.is_zero() && (&self.mantissa % &ten).is_zero() {
            self.mantissa /= &ten;
            self.scale -= 1;
        }
    }

    pub fn is_zero(&self) -> bool {
        self.mantissa.is_zero()
    }

    pub fn is_negative(&self) -> bool {
        self.mantissa < IBig::ZERO
    }

    pub fn is_whole(&self) -> bool {
        self.scale <= 0
    }

    /// The value as an `i64`, if it is a whole number that fits.
    pub fn to_i64(&self) -> Option<i64> {
        if !self.is_whole() || self.exponent() > 18 {
            return None;
        }
        i64::try_from(self.mantissa_at(0)).ok()
    }

    pub fn add(&self, other: &Number) -> Option<Number> {
        let scale = self.scale.max(other.scale);
        Number::new(self.mantissa_at(scale) + other.mantissa_at(scale), scale)
    }

    pub fn subtract(&self, other: &Number) -> Option<Number> {
        self.add(&other.negate())
    }

    pub fn multiply(&self, other: &Number) -> Option<Number> {
        Number::new(&self.mantissa * &other.mantissa, self.scale + other.scale)
    }

    pub fn negate(&self) -> Number {
        Number { mantissa: -&self.mantissa, scale: self.scale }
    }

    /// The power of ten of the first digit: 2 for 345, and -3 for 0.0012.
    fn exponent(&self) -> i64 {
        let size: UBig = (&self.mantissa).abs().try_into().unwrap_or_default();
        if size.is_zero() {
            return 0;
        }
        let digits = match u64::try_from(&size) {
            Ok(small) => small.ilog10() as i64,
            Err(_) => size.ilog(&UBig::from(10u8)) as i64,
        };
        digits - self.scale
    }

    /// The mantissa this number has when written with `scale` decimal places,
    /// which must be at least as many as it needs.
    fn mantissa_at(&self, scale: i64) -> IBig {
        if scale == self.scale {
            return self.mantissa.clone();
        }
        &self.mantissa * power_of_ten(scale - self.scale)
    }

    /// Rounds to `places` decimals. A half rounds away from zero.
    fn round_to(&self, places: i64) -> Number {
        if self.scale <= places {
            return self.clone();
        }
        let unit = power_of_ten(self.scale - places);
        let half: IBig = &unit / 2;
        let half = if self.is_negative() { -half } else { half };
        let mut rounded = Number { mantissa: (&self.mantissa + half) / unit, scale: places };
        rounded.remove_trailing_zeros();
        if rounded.is_zero() {
            Number::zero()
        } else {
            rounded
        }
    }

    /// Rounds a result whose digits could go on for ever.
    fn rounded_result(&self) -> Number {
        self.round_to(result_places(self.exponent()))
    }
}

/// The decimal places to keep for a result whose first digit is at `exponent`.
fn result_places(exponent: i64) -> i64 {
    RESULT_DIGITS.max(RESULT_DIGITS - 1 - exponent).min(MAX_DIGITS)
}

fn power_of_ten(exponent: i64) -> IBig {
    IBig::from(10).pow(exponent as usize)
}

impl From<i64> for Number {
    fn from(value: i64) -> Self {
        let mut number = Number { mantissa: IBig::from(value), scale: 0 };
        number.remove_trailing_zeros();
        number
    }
}

impl Ord for Number {
    fn cmp(&self, other: &Self) -> Ordering {
        let scale = self.scale.max(other.scale);
        self.mantissa_at(scale).cmp(&other.mantissa_at(scale))
    }
}

impl PartialOrd for Number {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
