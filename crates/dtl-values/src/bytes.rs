//! Converting between text and bytes, for `to_bytes()` and `from_bytes()`.

use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    Hex,
    Base64,
    Base64Url,
    Latin1,
}

impl Encoding {
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "utf8" => Encoding::Utf8,
            "hex" => Encoding::Hex,
            "base64" => Encoding::Base64,
            "base64url" => Encoding::Base64Url,
            "latin1" => Encoding::Latin1,
            _ => return None,
        })
    }

    /// Gives `None` if `text` is not valid in this encoding.
    pub fn to_bytes(self, text: &str) -> Option<Vec<u8>> {
        match self {
            Encoding::Utf8 => Some(text.as_bytes().to_vec()),
            Encoding::Hex => hex_to_bytes(text),
            Encoding::Base64 => STANDARD.decode(text).ok(),
            Encoding::Base64Url => URL_SAFE_NO_PAD.decode(text).ok(),
            Encoding::Latin1 => text.chars().map(|c| u8::try_from(c).ok()).collect(),
        }
    }

    /// Gives `None` if `bytes` cannot be written in this encoding, which only
    /// happens for bytes that are not UTF-8.
    pub fn to_text(self, bytes: &[u8]) -> Option<String> {
        Some(match self {
            Encoding::Utf8 => std::str::from_utf8(bytes).ok()?.to_string(),
            Encoding::Hex => bytes.iter().map(|byte| format!("{byte:02x}")).collect(),
            Encoding::Base64 => STANDARD.encode(bytes),
            Encoding::Base64Url => URL_SAFE_NO_PAD.encode(bytes),
            Encoding::Latin1 => bytes.iter().map(|byte| char::from(*byte)).collect(),
        })
    }
}

fn hex_to_bytes(text: &str) -> Option<Vec<u8>> {
    let digits: Vec<u8> =
        text.chars().map(|c| c.to_digit(16).map(|digit| digit as u8)).collect::<Option<_>>()?;
    let pairs = digits.chunks(2);
    pairs.map(|pair| if let [high, low] = pair { Some(high << 4 | low) } else { None }).collect()
}
