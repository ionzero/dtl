//! Random values and UUIDs. The host supplies the randomness and the clock.

use super::args::{arg, text_or_undefined};
use super::Helper;
use crate::run::Context;
use crate::Error;
use dtl_values::{Kind, Number, Value};
use md5::Digest;

/// The most random values one call will make.
const MAX_COUNT: i64 = 1_000_000;

/// The characters that stand for each letter of a `random_string()` template.
const CHARACTERS: [(char, &str); 9] = [
    ('a', "abcdefghijklmnopqrstuvwxyz"),
    ('A', "ABCDEFGHIJKLMNOPQRSTUVWXYZ"),
    ('b', "bcdfghjklmnpqrstvwxyz"),
    ('B', "BCDFGHJKLMNPQRSTVWXYZ"),
    ('e', "aeiouy"),
    ('E', "AEIOUY"),
    ('F', "0123456789abcdef"),
    ('#', "0123456789"),
    ('!', PUNCTUATION),
];
const PUNCTUATION: &str = "~`!@#$%^&*()_+-={}[]:\";'<>?,./|\\";

pub fn helpers() -> Vec<Helper> {
    vec![
        Helper::new(&["rand", "math.rand"]).on(Kind::Number, |context, args| {
            let limit = context.whole(&args[0])?.filter(|limit| *limit > 0);
            Ok(limit
                .map_or(Value::Undefined, |limit| Value::from(context.below(limit as u64) as i64)))
        }),
        Helper::new(&["random", "math.random"]).on_any(|context, _| {
            let bits = u64::from_le_bytes(context.random()) >> 11;
            Ok(Number::from_f64(bits as f64 / (1_u64 << 53) as f64).into())
        }),
        Helper::new(&["random_bytes"]).on(Kind::Number, |context, args| {
            let count = context.whole(&args[0])?.filter(|count| (0..=MAX_COUNT).contains(count));
            let Some(count) = count else { return Ok(Value::Undefined) };
            let mut bytes = vec![0; count as usize];
            (context.run.options.random)(&mut bytes);
            Ok(Value::Array(bytes.into_iter().map(|byte| Value::from(i64::from(byte))).collect()))
        }),
        Helper::new(&["random_string"]).on(Kind::Text, random_string),
        Helper::new(&["uuid"]).on_each(&[Kind::Number, Kind::Undefined], uuid),
    ]
}

impl Context<'_> {
    fn random<const N: usize>(&self) -> [u8; N] {
        let mut bytes = [0; N];
        (self.run.options.random)(&mut bytes);
        bytes
    }

    /// A random whole number below `limit`, with every one equally likely.
    fn below(&self, limit: u64) -> u64 {
        let fair = u64::MAX - u64::MAX % limit;
        loop {
            let value = u64::from_le_bytes(self.random());
            if value < fair {
                return value % limit;
            }
        }
    }
}

/// Replaces each character of a template with a random one of its kind. The
/// kinds can be given as an object, or as text to choose from everywhere.
fn random_string(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let template = context.text(&args[0])?.unwrap_or_default();
    let mut kinds: Vec<(String, Vec<char>)> = Vec::new();
    let mut add = |kind: &str, choices: &str| kinds.push((kind.into(), choices.chars().collect()));
    // The first kind is used for characters that have none of their own.
    match arg(args, 1) {
        Value::Object(given) => {
            for (kind, choices) in given.iter() {
                add(&kind, &context.text(&choices)?.unwrap_or_default());
            }
        }
        Value::Text(choices) => add("", &choices),
        _ => {
            let printable = ["a", "A", "#", "!"].map(|kind| {
                CHARACTERS.iter().find(|(c, _)| kind.starts_with(*c)).map_or("", |(_, all)| all)
            });
            add(".", &printable.concat());
            CHARACTERS.iter().for_each(|(kind, choices)| add(&kind.to_string(), choices));
        }
    }
    let mut out = String::new();
    for c in template.chars() {
        let kind = kinds.iter().find(|(kind, _)| kind.chars().eq([c])).or(kinds.first());
        let Some((_, choices)) = kind.filter(|(_, choices)| !choices.is_empty()) else {
            return Ok(Value::Undefined);
        };
        out.push(choices[context.below(choices.len() as u64) as usize]);
    }
    Ok(Value::text(out))
}

/// Versions 1 and 4 are made from the time and random bytes. Versions 3 and 5
/// are made from a name, and need a namespace that is itself a UUID.
fn uuid(context: &Context, args: &[Value]) -> Result<Value, Error> {
    let version = if args[0].is_missing() { Some(4) } else { context.whole(&args[0])? };
    let bytes = match version {
        Some(1) => Some(time_bytes((context.run.options.clock)(), context.random())),
        Some(4) => Some(context.random()),
        Some(3 | 5) => {
            let name = context.text(&arg(args, 1))?;
            let namespace = context.text(&arg(args, 2))?.and_then(|text| read_uuid(&text));
            name.zip(namespace).map(|(name, namespace)| {
                let data = [&namespace, name.as_bytes()].concat();
                let hash = match version {
                    Some(3) => md5::Md5::digest(&data).to_vec(),
                    _ => sha1::Sha1::digest(&data).to_vec(),
                };
                std::array::from_fn(|at| hash[at])
            })
        }
        _ => None,
    };
    let write = |bytes| write_uuid(bytes, version.unwrap_or(4) as u8);
    Ok(text_or_undefined(bytes.map(write)))
}

/// Lays out a version 1 UUID: the time in units of 100 ns since 1582, then a
/// random sequence and node.
fn time_bytes(milliseconds: i64, mut bytes: [u8; 16]) -> [u8; 16] {
    let within_millisecond = u64::from(u16::from_le_bytes([bytes[0], bytes[1]])) % 10_000;
    let ticks = (milliseconds + 12_219_292_800_000) as u64 * 10_000 + within_millisecond;
    let ticks = ticks.to_be_bytes();
    bytes[..4].copy_from_slice(&ticks[4..]);
    bytes[4..6].copy_from_slice(&ticks[2..4]);
    bytes[6..8].copy_from_slice(&ticks[..2]);
    bytes[10] |= 1; // Marks the node as random, not a network address.
    bytes
}

fn read_uuid(text: &str) -> Option<[u8; 16]> {
    let dashes = [8, 13, 18, 23];
    if text.len() != 36 || !text.is_ascii() || dashes.iter().any(|at| text.as_bytes()[*at] != b'-')
    {
        return None;
    }
    let digits = text.replace('-', "");
    let bytes = dtl_values::bytes::Encoding::Hex.to_bytes(&digits)?;
    bytes.try_into().ok()
}

fn write_uuid(mut bytes: [u8; 16], version: u8) -> String {
    bytes[6] = bytes[6] & 0x0f | version << 4;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    [&hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..]].join("-")
}
