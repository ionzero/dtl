//! `hash()` and `scrypt()`.

use super::args::{arg, optional, text_or_undefined};
use super::Helper;
use crate::run::Context;
use crate::Error;
use dtl_values::bytes::Encoding;
use dtl_values::{Kind, Value};
use md5::Digest;
use std::sync::Arc;

pub fn helpers() -> Vec<Helper> {
    vec![
        Helper::new(&["hash"]).on(Kind::Text, hash),
        Helper::new(&["scrypt"]).on_each(&[Kind::Text, Kind::Bytes], scrypt),
    ]
}

impl Context<'_> {
    /// Text and bytes as bytes, and a number as the bytes of its text.
    fn data(&self, value: &Value) -> Result<Option<Arc<[u8]>>, Error> {
        match value {
            Value::Number(number) => Ok(Some(Arc::from(number.to_string().as_bytes()))),
            other => Ok(self.coercer().bytes(other)?.usable()),
        }
    }
}

fn hash(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let method = context.text(&args[0])?.unwrap_or_default().to_lowercase().replace('-', "");
    let Some(data) = context.data(&arg(args, 1))? else { return Ok(Value::Undefined) };
    let digest = match method.as_str() {
        "md5" => md5::Md5::digest(&data).to_vec(),
        "sha1" => sha1::Sha1::digest(&data).to_vec(),
        "sha256" => sha2::Sha256::digest(&data).to_vec(),
        "sha512" => sha2::Sha512::digest(&data).to_vec(),
        _ => return Ok(Value::Undefined),
    };
    Ok(text_or_undefined(Encoding::Hex.to_text(&digest)))
}

const DEFAULT_KEY_LENGTH: i64 = 64;
const MAX_KEY_LENGTH: i64 = 1_024;
const DEFAULT_MEMORY: i64 = 64 << 20;
/// A transform can ask for more memory than the default, but not beyond this.
const MAX_MEMORY: i64 = 256 << 20;

/// `scrypt(password salt [length] [options])`. The options are `N` (or `cost`),
/// `r` (or `blockSize`), `p` (or `parallelization`) and `maxmem`.
fn scrypt(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let (password, salt) = (context.data(&args[0])?, context.data(&arg(args, 1))?);
    let (Some(password), Some(salt)) = (password, salt) else { return Ok(Value::Undefined) };
    // The length can be left out: scrypt(password salt options).
    let (length, options) = match arg(args, 2) {
        options @ Value::Object(_) => (Value::Undefined, options),
        length => (length, arg(args, 3)),
    };
    let option = |names: &[&str], default: i64| -> Result<Option<i64>, Error> {
        let Value::Object(options) = &options else { return Ok(Some(default)) };
        let given = names.iter().filter_map(|name| options.get(name)).find(|v| !v.is_missing());
        given.map_or(Ok(Some(default)), |value| context.whole(&value))
    };
    let length = match optional(&[length], 0) {
        Some(length) => context.whole(length)?,
        None => Some(DEFAULT_KEY_LENGTH),
    };
    let settings = [
        length.filter(|length| (1..=MAX_KEY_LENGTH).contains(length)),
        option(&["N", "cost"], 32_768)?.filter(|n| *n > 1 && n.count_ones() == 1),
        option(&["r", "blockSize"], 8)?.filter(|r| (1..=1_024).contains(r)),
        option(&["p", "parallelization"], 1)?.filter(|p| (1..=16).contains(p)),
        option(&["maxmem"], DEFAULT_MEMORY)?,
    ];
    let [Some(length), Some(n), Some(r), Some(p), Some(memory)] = settings else {
        return Ok(Value::Undefined);
    };
    if n.saturating_mul(128 * r) > memory.min(MAX_MEMORY) {
        return Ok(Value::Undefined);
    }
    let mut key = vec![0; length as usize];
    let derived = scrypt::Params::new(n.ilog2() as u8, r as u32, p as u32, length as usize)
        .ok()
        .and_then(|params| scrypt::scrypt(&password, &salt, &params, &mut key).ok());
    Ok(text_or_undefined(derived.and_then(|()| Encoding::Hex.to_text(&key))))
}
