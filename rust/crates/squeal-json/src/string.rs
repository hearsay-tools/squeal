//! A JavaScript string: UTF-16 code units, a lone surrogate included.
//!
//! JavaScript strings are sequences of 16-bit code units, not Unicode scalar values: `JSON.parse`
//! accepts `"\ud800"`, and `"😀".slice(0, 1)` is a lone high surrogate, which `JSON.stringify`
//! writes back as `"\ud83d"`. A Rust `String` cannot hold either, so a [`JsString`] holds a
//! well-formed string as a `String` and an ill-formed one as its code units.
//!
//! Why two forms and not WTF-8: almost every string Squeal reads is well-formed, and as a
//! `String` it costs nothing and lends a `&str` ([`JsString::as_str`]) to every caller. The rare
//! ill-formed one is a `Vec<u16>`, where JavaScript's length, slice and concatenation are the
//! plain code-unit operations. Hand-rolled WTF-8 would need its own decoder and a surrogate join
//! on every concatenation; this reuses std's UTF-8/UTF-16 conversions.
//!
//! The lossy UTF-8 form ([`JsString::to_string_lossy`], each lone surrogate as U+FFFD) is what
//! Node writes where it encodes a JavaScript string as UTF-8: `createHash().update(string)` and
//! binding a string as SQLite TEXT. Use it there and nowhere else.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::fmt;

/// A JavaScript string value; see the module documentation.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct JsString(Repr);

/// The `Units` form holds at least one lone surrogate: a well-formed string is always `Utf8`, so
/// the derived equality compares code units.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Repr {
    Utf8(String),
    Units(Vec<u16>),
}

impl JsString {
    pub fn new() -> Self {
        Self(Repr::Utf8(String::new()))
    }

    /// How many bytes the text takes.
    pub fn size(&self) -> usize {
        match &self.0 {
            Repr::Utf8(text) => text.len(),
            Repr::Units(units) => size_of_val(&**units),
        }
    }

    /// The string of these code units, lone surrogates kept.
    pub fn from_utf16(units: Vec<u16>) -> Self {
        match String::from_utf16(&units) {
            Ok(text) => Self(Repr::Utf8(text)),
            Err(_) => Self(Repr::Units(units)),
        }
    }

    /// The string as Rust text, `None` when it holds a lone surrogate.
    pub fn as_str(&self) -> Option<&str> {
        match &self.0 {
            Repr::Utf8(text) => Some(text),
            Repr::Units(_) => None,
        }
    }

    /// Whether the string holds no lone surrogate (`String.prototype.isWellFormed`).
    pub fn is_well_formed(&self) -> bool {
        matches!(self.0, Repr::Utf8(_))
    }

    /// The string as Node encodes it to UTF-8: each lone surrogate becomes U+FFFD. Only where
    /// Node itself encodes (a hash's input, a SQLite TEXT binding).
    pub fn to_string_lossy(&self) -> Cow<'_, str> {
        match &self.0 {
            Repr::Utf8(text) => Cow::Borrowed(text),
            Repr::Units(units) => Cow::Owned(String::from_utf16_lossy(units)),
        }
    }

    /// The code units.
    pub fn units(&self) -> impl Iterator<Item = u16> + '_ {
        let (text, units): (&str, &[u16]) = match &self.0 {
            Repr::Utf8(text) => (text, &[]),
            Repr::Units(units) => ("", units),
        };
        text.encode_utf16().chain(units.iter().copied())
    }

    /// The code points, each lone surrogate as `Err(unit)`.
    pub fn code_points(&self) -> impl Iterator<Item = Result<char, u16>> + '_ {
        char::decode_utf16(self.units()).map(|c| c.map_err(|e| e.unpaired_surrogate()))
    }

    /// `length`: the number of code units.
    pub fn len_utf16(&self) -> usize {
        match &self.0 {
            Repr::Utf8(text) => text.encode_utf16().count(),
            Repr::Units(units) => units.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        match &self.0 {
            Repr::Utf8(text) => text.is_empty(),
            Repr::Units(units) => units.is_empty(),
        }
    }

    /// `slice(from, to)` with non-negative offsets in code units, clamped to the string. A cut
    /// inside a surrogate pair keeps the lone half, as JavaScript does.
    pub fn slice(&self, from: usize, to: usize) -> JsString {
        let units: Vec<u16> = self.units().collect();
        let to = to.min(units.len());
        let from = from.min(to);
        Self::from_utf16(units[from..to].to_vec())
    }

    /// `this + text`.
    pub fn push_str(&mut self, text: &str) {
        match &mut self.0 {
            Repr::Utf8(own) => own.push_str(text),
            Repr::Units(units) => {
                units.extend(text.encode_utf16());
                self.settle();
            }
        }
    }

    /// `this + other`: a lone high surrogate at the end and a lone low one at the start of
    /// `other` join into one pair, as their code units do in JavaScript.
    pub fn push_js(&mut self, other: &JsString) {
        match (&mut self.0, &other.0) {
            (Repr::Utf8(own), Repr::Utf8(text)) => own.push_str(text),
            _ => {
                let mut units: Vec<u16> = self.units().collect();
                units.extend(other.units());
                *self = Self::from_utf16(units);
            }
        }
    }

    /// Back to the `Utf8` form when the units became well-formed.
    fn settle(&mut self) {
        if let Repr::Units(units) = &self.0
            && let Ok(text) = String::from_utf16(units)
        {
            self.0 = Repr::Utf8(text);
        }
    }
}

impl Default for JsString {
    fn default() -> Self {
        Self::new()
    }
}

impl From<&str> for JsString {
    fn from(text: &str) -> Self {
        Self(Repr::Utf8(text.to_owned()))
    }
}

impl From<String> for JsString {
    fn from(text: String) -> Self {
        Self(Repr::Utf8(text))
    }
}

impl From<&String> for JsString {
    fn from(text: &String) -> Self {
        Self(Repr::Utf8(text.clone()))
    }
}

impl From<&JsString> for JsString {
    fn from(text: &JsString) -> Self {
        text.clone()
    }
}

impl PartialEq<str> for JsString {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == Some(other)
    }
}

impl PartialEq<&str> for JsString {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == Some(*other)
    }
}

/// JavaScript's `<` on strings: code units, not code points (an astral character sorts before
/// U+E000 to U+FFFF).
impl Ord for JsString {
    fn cmp(&self, other: &Self) -> Ordering {
        self.units().cmp(other.units())
    }
}

impl PartialOrd for JsString {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The lossy text: for messages, never for output that must match Node's bytes.
impl fmt::Display for JsString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_string_lossy())
    }
}

/// A Rust string literal, with each lone surrogate as `\u{d800}`.
impl fmt::Debug for JsString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("\"")?;
        for point in self.code_points() {
            match point {
                Ok(c) => write!(f, "{}", c.escape_debug())?,
                Err(unit) => write!(f, "\\u{{{unit:x}}}")?,
            }
        }
        f.write_str("\"")
    }
}

#[cfg(test)]
mod tests {
    use super::JsString;

    const EMOJI: &str = "x\u{1F600}y";

    #[test]
    fn a_cut_pair_keeps_its_lone_half() {
        let text = JsString::from(EMOJI);
        assert_eq!(text.len_utf16(), 4);
        let head = text.slice(0, 2);
        assert!(!head.is_well_formed());
        assert_eq!(head.units().collect::<Vec<_>>(), [0x78, 0xD83D]);
        assert_eq!(head.to_string_lossy(), "x\u{FFFD}");
        assert_eq!(format!("{head:?}"), "\"x\\u{d83d}\"");
        assert_eq!(text.slice(3, 99), "y");
        assert_eq!(text.slice(5, 2), "");
    }

    #[test]
    fn halves_join_back_into_one_pair() {
        let text = JsString::from(EMOJI);
        let mut head = text.slice(0, 2);
        head.push_js(&text.slice(2, 4));
        assert_eq!(head, text);
        assert_eq!(head.as_str(), Some(EMOJI));
        let mut lone = text.slice(0, 2);
        lone.push_str("...");
        assert_eq!(lone.len_utf16(), 5);
        assert!(!lone.is_well_formed());
    }

    #[test]
    fn orders_by_code_units() {
        let astral = JsString::from("\u{1F600}");
        let private = JsString::from("\u{E000}");
        assert!(astral < private);
        assert!("\u{1F600}" > "\u{E000}", "UTF-8 bytes order the other way");
    }

    #[test]
    fn code_points_name_each_lone_surrogate() {
        let text = JsString::from_utf16(vec![0xDC00, 0x61, 0xD83D, 0xDE00, 0xD800]);
        let points: Vec<_> = text.code_points().collect();
        assert_eq!(points, [Err(0xDC00), Ok('a'), Ok('\u{1F600}'), Err(0xD800)]);
    }
}
