//! A reversible view for Rust's string patterns. Each UTF-16 unit is one scalar:
//! surrogates map to U+10000..U+107FF, which no other unit can produce (even a
//! real U+10000 becomes two mapped units). These patterns test only BMP literals
//! and classes. Map literal temp roots too. Replacements introduce only ASCII.

use squeal_json::JsString;
use std::borrow::Cow;

pub(crate) fn pattern_text(text: &JsString) -> Cow<'_, str> {
    if let Some(s) = text.as_str()
        && s.chars().all(|c| c <= '\u{ffff}')
    {
        return Cow::Borrowed(s);
    }
    Cow::Owned(encode(text.units()))
}

pub(super) fn encode(units: impl Iterator<Item = u16>) -> String {
    units
        .map(|u| {
            let n = u32::from(u);
            char::from_u32(n).unwrap_or_else(|| char::from_u32(n - 0xd800 + 0x10000).unwrap())
        })
        .collect()
}

pub(crate) fn restore(text: String) -> JsString {
    if text.chars().all(|c| c <= '\u{ffff}') {
        return text.into();
    }
    JsString::from_utf16(
        text.chars()
            .map(|c| {
                let n = c as u32;
                if n < 0x10000 {
                    n as u16
                } else {
                    (n - 0x10000 + 0xd800) as u16
                }
            })
            .collect(),
    )
}
