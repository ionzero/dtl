//! Reading YAML 1.2. Numbers keep every digit.

use dtl::values::{Number, Object};
use dtl::{Value, MAX_DATA_DEPTH};
use saphyr_parser::{Event, Parser, ScalarStyle, StrInput};
use std::collections::HashMap;
use std::sync::Arc;

pub fn parse(text: &str) -> Result<Value, String> {
    let mut reader = Reader { events: Parser::new_from_str(text), anchors: HashMap::new() };
    let mut document = None;
    loop {
        match reader.next()? {
            Event::StreamEnd => return Ok(document.unwrap_or_default()),
            Event::DocumentStart(_) if document.is_some() => {
                return Err("there is more than one document in the file".into());
            }
            Event::DocumentStart(_) => {
                let first = reader.next()?;
                document = Some(reader.value(first, 0)?);
            }
            _ => {}
        }
    }
}

struct Reader<'t> {
    events: Parser<'t, StrInput<'t>>,
    /// Values that were given a name with `&`, to be used again with `*`.
    anchors: HashMap<usize, Value>,
}

impl<'t> Reader<'t> {
    fn next(&mut self) -> Result<Event<'t>, String> {
        match self.events.next() {
            Some(Ok((event, _))) => Ok(event),
            Some(Err(error)) => Err(error.to_string()),
            None => Ok(Event::StreamEnd),
        }
    }

    /// Reads the value that starts with `event`.
    fn value(&mut self, event: Event<'t>, depth: usize) -> Result<Value, String> {
        if depth > MAX_DATA_DEPTH {
            return Err(format!("nested more than {MAX_DATA_DEPTH} levels deep"));
        }
        let (anchor, value) = match event {
            Event::Alias(anchor) => {
                return self.anchors.get(&anchor).cloned().ok_or("an alias has no anchor".into());
            }
            Event::Scalar(text, style, anchor, tag) => {
                let is_text =
                    tag.is_some_and(|tag| tag.is_yaml_core_schema() && tag.suffix == "str");
                let plain = style == ScalarStyle::Plain && !is_text;
                (anchor, if plain { plain_value(&text) } else { Value::text(&*text) })
            }
            Event::SequenceStart(anchor, _) => (anchor, self.list(depth)?),
            Event::MappingStart(anchor, _) => (anchor, self.object(depth)?),
            _ => return Err("a value is missing".into()),
        };
        if anchor > 0 {
            self.anchors.insert(anchor, value.clone());
        }
        Ok(value)
    }

    fn list(&mut self, depth: usize) -> Result<Value, String> {
        let mut items = Vec::new();
        loop {
            match self.next()? {
                Event::SequenceEnd => return Ok(items.into()),
                event => items.push(self.value(event, depth + 1)?),
            }
        }
    }

    fn object(&mut self, depth: usize) -> Result<Value, String> {
        let mut fields = Object::default();
        loop {
            let key: Arc<str> = match self.next()? {
                Event::MappingEnd => return Ok(Value::Object(fields)),
                event => match self.value(event, depth + 1)? {
                    Value::Text(key) => key,
                    Value::Undefined | Value::Null => "".into(),
                    other => dtl::values::to_json(&other).unwrap_or_default().to_string().into(),
                },
            };
            if fields.get(&key).is_some() {
                return Err(format!("the key {key} is used twice"));
            }
            let event = self.next()?;
            fields.extend([(key, self.value(event, depth + 1)?)]);
        }
    }
}

/// What a word without quotes means, by the core schema of YAML 1.2.
fn plain_value(text: &str) -> Value {
    match text {
        "" | "~" | "null" | "Null" | "NULL" => Value::Null,
        "true" | "True" | "TRUE" => true.into(),
        "false" | "False" | "FALSE" => false.into(),
        text if is_number(text) => {
            let digits = text.strip_prefix('+').unwrap_or(text);
            // `5.` and `5.e3` are numbers in YAML, but not in DTL.
            Number::parse(digits.replace(".e", "e").replace(".E", "E").trim_end_matches('.')).into()
        }
        text => match text.trim_start_matches(['+', '-']) {
            // Not numbers in DTL.
            ".inf" | ".Inf" | ".INF" | ".nan" | ".NaN" | ".NAN" => Value::Undefined,
            _ => Value::text(text),
        },
    }
}

/// Whether YAML reads this as a number.
pub fn is_number(text: &str) -> bool {
    if let Some(digits) = text.strip_prefix("0x") {
        return !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_hexdigit());
    }
    if let Some(digits) = text.strip_prefix("0o") {
        return !digits.is_empty() && digits.bytes().all(|b| (b'0'..=b'7').contains(&b));
    }
    let unsigned = |text: &str| text.strip_prefix(['+', '-']).unwrap_or(text).to_string();
    let is_digits = |text: &str| text.bytes().all(|b| b.is_ascii_digit());
    let text = unsigned(text);
    let (number, exponent) = match text.split_once(['e', 'E']) {
        Some((number, exponent)) => (number, Some(unsigned(exponent))),
        None => (text.as_str(), None),
    };
    let (whole, fraction) = number.split_once('.').unwrap_or((number, ""));
    is_digits(whole)
        && is_digits(fraction)
        && !(whole.is_empty() && fraction.is_empty())
        && exponent.is_none_or(|digits| !digits.is_empty() && is_digits(&digits))
}

/// Whether YAML reads this as a number, a boolean, or nothing.
pub fn is_word(text: &str) -> bool {
    !matches!(plain_value(text), Value::Text(_))
}
