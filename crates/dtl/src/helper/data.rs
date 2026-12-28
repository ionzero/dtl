//! Helpers for bytes, bits and JSON, and for looking at data.

use super::args::{arg, optional, text_or_undefined};
use super::language::is_empty;
use super::Helper;
use crate::run::Context;
use crate::Error;
use dtl_values::bytes::Encoding;
use dtl_values::{from_json, Coercer, Kind, Number, Object, Value};
use std::sync::Arc;

pub fn helpers() -> Vec<Helper> {
    vec![
        Helper::new(&["fne"]).on_any(|_, args| {
            Ok(args.iter().find(|arg| !is_empty(arg)).cloned().unwrap_or_default())
        }),
        Helper::new(&["debug", "@"]).on_any(|context, args| {
            let (label, value) = match args {
                [label, value, ..] => (context.text(label)?, value),
                _ => (None, &args[0]),
            };
            context.debug(label.as_deref().unwrap_or("debug"), value);
            Ok(value.clone())
        }),
        Helper::new(&["from_json"]).on(Kind::Text, |context, args| {
            let text = context.text(&args[0])?.unwrap_or_default();
            Ok(serde_json::from_str(&text).map_or(Value::Undefined, from_json))
        }),
        Helper::new(&["to_json"]).on_any(super::json::to_json),
        Helper::new(&["to_base64"]).on_each(&[Kind::Text, Kind::Bytes], |context, args| {
            let bytes = context.coercer().bytes(&args[0])?.usable();
            Ok(text_or_undefined(bytes.and_then(|bytes| Encoding::Base64.to_text(&bytes))))
        }),
        Helper::new(&["from_base64"]).on(Kind::Text, |context, args| {
            let text = context.text(&args[0])?.unwrap_or_default();
            Ok(Encoding::Base64.to_bytes(&text).map_or(Value::Undefined, Value::bytes))
        }),
        Helper::new(&["to_hex"])
            .on_each(&[Kind::Bytes, Kind::Array], |context, args| {
                let bytes = context.coercer().bytes(&args[0])?.usable();
                Ok(text_or_undefined(bytes.and_then(|bytes| Encoding::Hex.to_text(&bytes))))
            })
            .on(Kind::Number, |context, args| {
                let digits = context.number(&args[0])?.filter(|number| !number.is_negative());
                let digits = digits.and_then(|number| number.in_base(16));
                let even = |digits: String| match digits.len() % 2 {
                    0 => digits,
                    _ => format!("0{digits}"),
                };
                Ok(text_or_undefined(digits.map(even)))
            }),
        Helper::new(&["bit_group"])
            .on(Kind::Number, |context, args| {
                let number = context.number(&args[0])?;
                let number = number.filter(Number::is_whole).and_then(|number| number.to_i64());
                let bytes = match number {
                    Some(byte @ 0..=0xff) => vec![byte as u8],
                    Some(word @ 0..=0xffff_ffff) => (word as u32).to_be_bytes().to_vec(),
                    _ => return Ok(Value::Undefined),
                };
                bit_group(context, &bytes, args)
            })
            .on_each(&[Kind::Bytes, Kind::Text, Kind::Array], |context, args| {
                let Some(bytes) = context.coercer().bytes(&args[0])?.usable() else {
                    return Ok(Value::Undefined);
                };
                bit_group(context, &bytes, args)
            }),
        Helper::new(&["remap"]).on_each(&[Kind::Array, Kind::Bytes, Kind::Text], remap),
        Helper::new(&["bignumber_clean"]).on_any(|_, args| {
            Ok(if arg(args, 1).is_true() { numbers_as_text(&args[0]) } else { args[0].clone() })
        }),
    ]
}

/// Copies data with every number turned into text.
pub fn numbers_as_text(value: &Value) -> Value {
    match value {
        Value::Number(number) => Value::text(number.to_string()),
        Value::Array(items) => {
            Value::Array(items.iter().map(|item| numbers_as_text(&item)).collect())
        }
        Value::Object(fields) => {
            let field = |(key, value): (Arc<str>, Value)| (key, numbers_as_text(&value));
            Value::Object(fields.iter().map(field).collect::<Object>())
        }
        other => other.clone(),
    }
}

/// Reads bytes as one run of bits, and splits it into numbers of `size` bits.
/// The last is filled up with zeros.
fn bit_group(context: &Context, bytes: &[u8], args: &[Value]) -> Result<Value, Error> {
    let size = context.whole(&arg(args, 1))?.filter(|size| (1..=32).contains(size));
    let Some(size) = size else { return Ok(Value::Undefined) };
    context.run.tally_items().add_values(bytes.len().saturating_mul(8) / size as usize)?;
    let bits: Vec<u8> =
        bytes.iter().flat_map(|byte| (0..8).rev().map(move |at| byte >> at & 1)).collect();
    let group = |bits: &[u8]| {
        let value = bits.iter().fold(0, |value, bit| value << 1 | i64::from(*bit));
        Value::from(value << (size as usize - bits.len()))
    };
    Ok(Value::Array(bits.chunks(size as usize).map(group).collect()))
}

/// Replaces each item by looking it up in an alphabet: a list, an object, the
/// characters of some text, or a transform. Text and bytes are looked up byte
/// by byte, and text gives text.
fn remap(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let items: Vec<Value> = match &args[0] {
        Value::Array(items) => items.iter().collect(),
        other => {
            let bytes = context.coercer().bytes(other)?.usable().unwrap_or_default();
            bytes.iter().map(|byte| Value::from(i64::from(*byte))).collect()
        }
    };
    let Some(alphabet) = optional(args, 1) else { return Ok(Value::Undefined) };
    let is_transform = matches!(alphabet, Value::Text(name)
        if dtl_syntax::extract(name).is_some() || !context.named(name).is_missing());
    let look_up = |item: Value| match alphabet {
        transform if is_transform => context.transform(item, transform),
        Value::Text(letters) => {
            let at = context.whole(&item)?.and_then(|at| usize::try_from(at).ok());
            let letter = at.and_then(|at| letters.chars().nth(at));
            Ok(text_or_undefined(letter.map(String::from)))
        }
        Value::Object(fields) => {
            Ok(context.text(&item)?.and_then(|key| fields.get(&key)).unwrap_or_default())
        }
        list => {
            let at = context.whole(&item)?.and_then(|at| usize::try_from(at).ok());
            Ok(at.and_then(|at| Coercer::default().array(list).get(at)).unwrap_or_default())
        }
    };
    let mapped: Vec<Value> = context.collect(items.into_iter().map(look_up))?;
    Ok(match &args[0] {
        Value::Text(_) => text_or_undefined(context.join(&mapped, "")?),
        _ => mapped.into(),
    })
}
