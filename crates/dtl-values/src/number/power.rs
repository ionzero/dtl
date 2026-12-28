use super::{Number, MAX_DIGITS, RESULT_DIGITS};
use dashu_float::round::mode::HalfAway;
use dashu_float::{Context, DBig};
use dashu_int::IBig;

/// Extra digits carried through a calculation so that rounding errors stay
/// well away from the digits that are kept.
const GUARD_DIGITS: i64 = 15;

impl Number {
    /// Raises to a power. Gives `None` when there is no real answer, such as
    /// for `0 ^ -1` or `(0-2) ^ 0.5`, or when the answer is too large.
    pub fn power(&self, exponent: &Number) -> Option<Number> {
        let one = Number::from(1);
        if exponent.is_zero() || *self == one {
            return Some(one);
        }
        if self.is_zero() {
            return if exponent.is_negative() { None } else { Some(Number::zero()) };
        }
        if self.is_negative() {
            if !exponent.is_whole() {
                return None;
            }
            let size = self.negate().power(exponent)?;
            return Some(if exponent.is_odd() { size.negate() } else { size });
        }
        let digits = self.log10().multiply(exponent)?;
        if digits >= Number::from(MAX_DIGITS + 1) {
            return None;
        }
        if digits <= Number::from(-MAX_DIGITS - 1) {
            return Some(Number::zero());
        }
        self.exact_power(exponent).or_else(|| self.rounded_power(exponent, &digits))
    }

    /// Raises e, the base of natural logarithms, to this power.
    pub fn exponential(&self) -> Option<Number> {
        // Every 2.3 adds a digit, so anything past this is too large.
        let limit = Number::from(3 * MAX_DIGITS);
        if *self > limit {
            return None;
        }
        if *self < limit.negate() {
            return Some(Number::zero());
        }
        let whole_digits = self.truncate().to_i64()?.max(0) / 2;
        let context =
            Context::<HalfAway>::new((whole_digits + RESULT_DIGITS + GUARD_DIGITS) as usize);
        let answer = context.exp(self.to_float().repr(), None).ok()?;
        Some(Number::from_float(&answer.value())?.rounded_result())
    }

    /// Multiplies out a positive whole power, if every digit can be kept.
    fn exact_power(&self, exponent: &Number) -> Option<Number> {
        let times = exponent.to_i64().filter(|times| *times > 0)?;
        let scale = self.scale.checked_mul(times).filter(|scale| *scale <= MAX_DIGITS)?;
        Number::new(self.mantissa.pow(times as usize), scale)
    }

    /// `digits` is roughly the base-10 logarithm of the answer.
    fn rounded_power(&self, exponent: &Number, digits: &Number) -> Option<Number> {
        let whole_digits = digits.round_to(0).to_i64()?.max(0);
        let context =
            Context::<HalfAway>::new((whole_digits + RESULT_DIGITS + GUARD_DIGITS) as usize);
        let base = self.to_float();
        let answer = context.powf(base.repr(), exponent.to_float().repr(), None).ok()?;
        Some(Number::from_float(&answer.value())?.rounded_result())
    }

    fn is_odd(&self) -> bool {
        self.scale == 0 && !(&self.mantissa % IBig::from(2)).is_zero()
    }

    /// The base-10 logarithm of a positive number, to about 30 digits.
    fn log10(&self) -> Number {
        let context = Context::<HalfAway>::new(30);
        let ln = |value: &DBig| context.ln(value.repr(), None).ok().map(|ln| ln.value());
        let answer = ln(&self.to_float()).zip(ln(&DBig::from(10))).map(|(a, b)| a / b);
        answer.and_then(|value| Number::from_float(&value)).unwrap_or_else(Number::zero)
    }

    fn to_float(&self) -> DBig {
        DBig::from_parts(self.mantissa.clone(), -self.scale as isize)
    }

    fn from_float(value: &DBig) -> Option<Number> {
        Number::new(value.repr().significand().clone(), -(value.repr().exponent() as i64))
    }
}
