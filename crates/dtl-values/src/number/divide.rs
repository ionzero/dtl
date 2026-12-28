use super::{power_of_ten, result_places, Number};
use dashu_int::ops::Abs;

impl Number {
    /// Division. Dividing by zero has no answer.
    pub fn divide(&self, divisor: &Number) -> Option<Number> {
        if divisor.is_zero() {
            return None;
        }
        if self.is_zero() {
            return Some(Number::zero());
        }
        let places = result_places(self.quotient_exponent(divisor));
        // Work out one digit more than needed; that digit decides the rounding.
        let shift = places + 1 - self.scale + divisor.scale;
        let (top, bottom) = if shift >= 0 {
            (&self.mantissa * power_of_ten(shift), divisor.mantissa.clone())
        } else {
            (self.mantissa.clone(), &divisor.mantissa * power_of_ten(-shift))
        };
        let quotient = &top / &bottom;
        Number::new(quotient, places + 1).map(|number| number.round_to(places))
    }

    /// The remainder of a division that rounds towards zero, so it has the same
    /// sign as `self`: `-7 % 3` is `-1`.
    pub fn remainder(&self, divisor: &Number) -> Option<Number> {
        if divisor.is_zero() {
            return None;
        }
        let scale = self.scale.max(divisor.scale);
        Number::new(self.mantissa_at(scale) % divisor.mantissa_at(scale), scale)
    }

    /// The exponent of the first digit of `self / divisor`.
    fn quotient_exponent(&self, divisor: &Number) -> i64 {
        let estimate = self.exponent() - divisor.exponent();
        // Compare the leading digits to see whether the estimate is one too high.
        let scale = self.scale.max(divisor.scale - estimate);
        let top = self.mantissa_at(scale).abs();
        let bottom = Number { scale: divisor.scale - estimate, ..divisor.clone() };
        if top < bottom.mantissa_at(scale).abs() {
            estimate - 1
        } else {
            estimate
        }
    }
}
