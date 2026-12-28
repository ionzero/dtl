//! `math.*`, and `tofixed()`.
//!
//! Functions that have an exact answer are exact. The rest work in double
//! precision, with the same code on every platform.

use super::args::{arg, optional};
use super::Helper;
use crate::run::Context;
use crate::Error;
use dtl_values::{Array, Kind, Number, Value};

pub fn helpers() -> Vec<Helper> {
    let mut helpers = vec![
        exact("abs", |number| number.absolute()),
        exact("ceil", |number| number.ceiling()),
        exact("floor", |number| number.floor()),
        exact("round", |number| number.round(0)),
        exact("trunc", |number| number.truncate()),
        exact("sign", |number| match number {
            zero if zero.is_zero() => 0.into(),
            negative if negative.is_negative() => (-1).into(),
            _ => 1.into(),
        }),
        exact("clz32", |number| i64::from(bits32(number).leading_zeros()).into()),
        Helper::new(&["math.sqrt"]).on(Kind::Number, |context, args| {
            Ok(context.number(&args[0])?.and_then(|number| square_root(&number)).into())
        }),
        Helper::new(&["math.exp"]).on(Kind::Number, |context, args| {
            Ok(context.number(&args[0])?.and_then(|number| number.exponential()).into())
        }),
        two("pow", |a, b| a.power(b)),
        two("atan2", |a, b| Number::from_f64(libm::atan2(a.to_f64(), b.to_f64()))),
        two("imul", |a, b| {
            let product = bits32(a).wrapping_mul(bits32(b)) as i32;
            Some(i64::from(product).into())
        }),
        many("max", |numbers| numbers.into_iter().max()),
        many("min", |numbers| numbers.into_iter().min()),
        many("hypot", |numbers| {
            let squares = numbers.iter().map(|number| number.multiply(number));
            let total = squares.reduce(|a, b| a?.add(&b?)).unwrap_or(Some(0.into()));
            square_root(&total?)
        }),
        Helper::new(&["tofixed"]).on(Kind::Number, to_fixed),
    ];
    helpers.extend(DOUBLES.map(|(name, function)| {
        Helper::new(&[&format!("math.{name}")]).on(Kind::Number, move |context, args| {
            let number = context.number(&args[0])?;
            Ok(number.and_then(|number| Number::from_f64(function(number.to_f64()))).into())
        })
    }));
    helpers.extend(CONSTANTS.map(|(name, digits)| {
        Helper::new(&[&format!("math.{name}")]).on_any(move |_, _| Ok(Number::parse(digits).into()))
    }));
    helpers
}

type OnDouble = fn(f64) -> f64;

const DOUBLES: [(&str, OnDouble); 19] = [
    ("acos", libm::acos),
    ("acosh", libm::acosh),
    ("asin", libm::asin),
    ("asinh", libm::asinh),
    ("atan", libm::atan),
    ("atanh", libm::atanh),
    ("cbrt", libm::cbrt),
    ("cos", libm::cos),
    ("cosh", libm::cosh),
    ("expm1", libm::expm1),
    ("fround", |number| f64::from(number as f32)),
    ("log", libm::log),
    ("log10", libm::log10),
    ("log1p", libm::log1p),
    ("log2", libm::log2),
    ("sin", libm::sin),
    ("sinh", libm::sinh),
    ("tan", libm::tan),
    ("tanh", libm::tanh),
];

const CONSTANTS: [(&str, &str); 8] = [
    ("E", "2.71828182845904523536"),
    ("LN10", "2.30258509299404568402"),
    ("LN2", "0.69314718055994530942"),
    ("LOG10E", "0.43429448190325182765"),
    ("LOG2E", "1.44269504088896340736"),
    ("PI", "3.14159265358979323846"),
    ("SQRT1_2", "0.70710678118654752440"),
    ("SQRT2", "1.41421356237309504880"),
];

fn square_root(number: &Number) -> Option<Number> {
    number.power(&Number::parse("0.5")?)
}

fn exact(name: &str, function: fn(&Number) -> Number) -> Helper {
    Helper::new(&[&format!("math.{name}")]).on(Kind::Number, move |context, args| {
        Ok(context.number(&args[0])?.map(|number| function(&number)).into())
    })
}

fn two(name: &str, function: fn(&Number, &Number) -> Option<Number>) -> Helper {
    Helper::new(&[&format!("math.{name}")]).on(Kind::Number, move |context, args| {
        let (a, b) = (context.number(&args[0])?, context.number(&arg(args, 1))?);
        Ok(a.zip(b).and_then(|(a, b)| function(&a, &b)).into())
    })
}

/// A function of any number of numbers, or of a list of them. As with `+`,
/// missing values are skipped, and one that is not a number spoils the result.
fn many(name: &str, function: fn(Vec<Number>) -> Option<Number>) -> Helper {
    let run = move |context: &Context, values: &Array| -> Result<Value, Error> {
        let mut numbers = Vec::with_capacity(values.len());
        for value in values.iter().filter(|value| !value.is_missing()) {
            match context.number(&value)? {
                Some(number) => numbers.push(number),
                None => return Ok(Value::Undefined),
            }
        }
        Ok(function(numbers).into())
    };
    Helper::new(&[&format!("math.{name}")])
        .on_each(&[Kind::Number, Kind::Undefined], move |context, args| {
            run(context, &args.to_vec().into())
        })
        .on(Kind::Array, move |context, args| run(context, &context.coercer().array(&args[0])))
}

/// The lowest 32 bits of a whole number, as integer hardware would hold it.
fn bits32(number: &Number) -> u32 {
    let size = Number::from(1 << 32);
    number.truncate().remainder(&size).and_then(|rest| rest.to_i64()).unwrap_or(0) as u32
}

/// The most decimal places `tofixed()` will write.
const MAX_PLACES: i64 = 1_000;

fn to_fixed(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let places = match optional(args, 1) {
        None => Some(0),
        Some(places) => context.whole(places)?.filter(|places| (0..=MAX_PLACES).contains(places)),
    };
    let (Some(number), Some(places)) = (context.number(&args[0])?, places) else {
        return Ok(Value::Undefined);
    };
    let as_text = arg(args, 2).is_true();
    Ok(if as_text {
        Value::text(number.to_fixed(places as usize))
    } else {
        Value::Number(number.round(places))
    })
}
