//! `JSON.parse`, giving the [`Value`] JavaScript would hold (ECMA-262 25.5.1, RFC 8259 grammar).
//!
//! Hand-written because `JSON.parse` accepts what serde_json refuses: an escaped lone surrogate
//! (`"\ud800"`, review wave 1 B2), which an error message or a runner argument can hold, and a
//! number beyond the double range (`1e400` is `Infinity`).
//!
//! Two differences from `JSON.parse` are deliberate. Nesting is limited to 1,000 arrays and
//! objects ([`parse`]), where Node 22.19 and 26.13 accept at least 100,000 (review wave 1-r2
//! R2-N2). A [`ParseError`]'s offset counts UTF-8 bytes of the text, not the UTF-16 positions
//! Node's messages give.

use std::collections::HashMap;
use std::fmt;

use crate::{JsString, MAX_SAFE_INTEGER, Object, Value, object::FEW};

/// Arrays and objects nested deeper than this are refused rather than overflow the stack of the
/// recursive parser. A local limit: `JSON.parse` on Node 22.19 and 26.13 accepts at least 100,000
/// levels (review wave 1-r2 R2-N2). Squeal's stored JSON nests a few levels. Whether runner JSON
/// keeps this limit or gets an iterative parser is decided before it is read here.
const MAX_DEPTH: usize = 1_000;
const TOO_DEEP: &str = "nested too deep";

/// Text that `JSON.parse` would refuse, or nesting deeper than 1,000 levels, which it would
/// accept ([`parse`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// Where reading stopped, in UTF-8 bytes from the start of the text: not a UTF-16 position as
    /// in Node's `SyntaxError` messages, which differ after a non-ASCII character.
    pub offset: usize,
    pub reason: &'static str,
}

impl ParseError {
    /// Whether the text was refused for its nesting, which valid JSON can have.
    pub fn too_deep(&self) -> bool {
        self.reason == TOO_DEEP
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid JSON at byte {}: {}", self.offset, self.reason)
    }
}

impl std::error::Error for ParseError {}

/// `text` parsed as `JSON.parse` does: a literal integer within `Number.MAX_SAFE_INTEGER` is a
/// [`Value::Int`]; any other number is the nearest double, a [`Value::Real`] (`1.0` prints `1`,
/// `9007199254740993` prints `9007199254740992`, `1e400` is infinite and prints `null`). Strings
/// keep lone surrogates ([`JsString`]). A repeated key keeps its first place and its last value;
/// objects enumerate in JavaScript's order ([`Object`]).
///
/// Nesting is limited: 1,000 arrays and objects inside one another parse, the 1,001st is a
/// [`ParseError`] (`nested too deep`, at the byte offset of its opening bracket), where
/// `JSON.parse` would go on. Errors give byte offsets ([`ParseError::offset`]).
pub fn parse(text: &str) -> Result<Value, ParseError> {
    parse_within(text, MAX_DEPTH)
}

/// As [`parse`], for a reader with a smaller limit: the array or object that is nested deeper
/// than `levels` is refused, [`ParseError::too_deep`].
pub fn parse_within(text: &str, levels: usize) -> Result<Value, ParseError> {
    let levels = levels.min(MAX_DEPTH);
    let mut parser = Parser {
        text,
        at: 0,
        levels,
    };
    parser.skip_space();
    let value = parser.value(0)?;
    parser.skip_space();
    if parser.at < text.len() {
        return parser.fail("unexpected text after the value");
    }
    Ok(value)
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
    levels: usize,
}

impl Parser<'_> {
    fn fail<T>(&self, reason: &'static str) -> Result<T, ParseError> {
        Err(ParseError {
            offset: self.at,
            reason,
        })
    }

    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    /// JSON's whitespace only: space, tab, line feed, carriage return.
    fn skip_space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    fn expect(&mut self, byte: u8, reason: &'static str) -> Result<(), ParseError> {
        if self.peek() != Some(byte) {
            return self.fail(reason);
        }
        self.at += 1;
        Ok(())
    }

    fn value(&mut self, depth: usize) -> Result<Value, ParseError> {
        match self.peek() {
            Some(b'{') => self.object(depth + 1),
            Some(b'[') => self.array(depth + 1),
            Some(b'"') => self.string().map(Value::String),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(_) => {
                for (word, value) in [
                    ("true", Value::Bool(true)),
                    ("false", Value::Bool(false)),
                    ("null", Value::Null),
                ] {
                    if self.text[self.at..].starts_with(word) {
                        self.at += word.len();
                        return Ok(value);
                    }
                }
                self.fail("expected a value")
            }
            None => self.fail("unexpected end of the text"),
        }
    }

    fn array(&mut self, depth: usize) -> Result<Value, ParseError> {
        if depth > self.levels {
            return self.fail(TOO_DEEP);
        }
        self.at += 1;
        let mut items = Vec::new();
        self.skip_space();
        if self.peek() == Some(b']') {
            self.at += 1;
            return Ok(Value::Array(items));
        }
        loop {
            self.skip_space();
            items.push(self.value(depth)?);
            self.skip_space();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b']') => {
                    self.at += 1;
                    return Ok(Value::Array(items));
                }
                _ => return self.fail("expected `,` or `]`"),
            }
        }
    }

    fn object(&mut self, depth: usize) -> Result<Value, ParseError> {
        if depth > self.levels {
            return self.fail(TOO_DEEP);
        }
        self.at += 1;
        let mut entries: Vec<(JsString, Value)> = Vec::new();
        // Most objects have a few names, each with one look at the others.
        let mut places: Option<HashMap<JsString, usize>> = None;
        self.skip_space();
        if self.peek() == Some(b'}') {
            self.at += 1;
            return Ok(Value::Object(Object::from_unique(entries)));
        }
        loop {
            self.skip_space();
            if self.peek() != Some(b'"') {
                return self.fail("expected a string key");
            }
            let key = self.string()?;
            self.skip_space();
            self.expect(b':', "expected `:`")?;
            self.skip_space();
            let value = self.value(depth)?;
            let place = match &places {
                Some(places) => places.get(&key).copied(),
                None => entries.iter().position(|(k, _)| *k == key),
            };
            if let Some(place) = place {
                entries[place].1 = value;
            } else {
                if let Some(places) = &mut places {
                    places.insert(key.clone(), entries.len());
                }
                entries.push((key, value));
                if places.is_none() && entries.len() > FEW {
                    let named = entries.iter().enumerate();
                    places = Some(named.map(|(at, (key, _))| (key.clone(), at)).collect());
                }
            }
            self.skip_space();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b'}') => {
                    self.at += 1;
                    return Ok(Value::Object(Object::from_unique(entries)));
                }
                _ => return self.fail("expected `,` or `}`"),
            }
        }
    }

    /// A string literal; `self.at` is on its opening quote.
    fn string(&mut self) -> Result<JsString, ParseError> {
        self.at += 1;
        let mut out = Units::default();
        loop {
            let rest = &self.text.as_bytes()[self.at..];
            let plain = rest
                .iter()
                .position(|&b| b == b'"' || b == b'\\' || b < 0x20)
                .unwrap_or(rest.len());
            out.push_str(&self.text[self.at..self.at + plain]);
            self.at += plain;
            match self.peek() {
                Some(b'"') => {
                    self.at += 1;
                    return Ok(out.finish());
                }
                Some(b'\\') => {
                    self.at += 1;
                    self.escape(&mut out)?;
                }
                Some(_) => return self.fail("a control character in a string"),
                None => return self.fail("an unterminated string"),
            }
        }
    }

    fn escape(&mut self, out: &mut Units) -> Result<(), ParseError> {
        let short = match self.peek() {
            Some(b'"') => '"',
            Some(b'\\') => '\\',
            Some(b'/') => '/',
            Some(b'b') => '\u{8}',
            Some(b'f') => '\u{c}',
            Some(b'n') => '\n',
            Some(b'r') => '\r',
            Some(b't') => '\t',
            Some(b'u') => {
                let hex = self
                    .text
                    .get(self.at + 1..self.at + 5)
                    .filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()));
                let Some(hex) = hex else {
                    return self.fail("expected four hex digits after `\\u`");
                };
                out.push_unit(u16::from_str_radix(hex, 16).expect("four hex digits"));
                self.at += 5;
                return Ok(());
            }
            _ => return self.fail("an unknown escape"),
        };
        out.push_unit(short as u16);
        self.at += 1;
        Ok(())
    }

    fn number(&mut self) -> Result<Value, ParseError> {
        let start = self.at;
        let digits = |p: &mut Self| {
            let from = p.at;
            while matches!(p.peek(), Some(b'0'..=b'9')) {
                p.at += 1;
            }
            p.at - from
        };
        if self.peek() == Some(b'-') {
            self.at += 1;
        }
        let whole_at = self.at;
        match digits(self) {
            0 => return self.fail("expected a digit"),
            n if n > 1 && self.text.as_bytes()[whole_at] == b'0' => {
                self.at = whole_at + 1;
                return self.fail("a leading zero");
            }
            _ => {}
        }
        let mut integer = true;
        if self.peek() == Some(b'.') {
            integer = false;
            self.at += 1;
            if digits(self) == 0 {
                return self.fail("expected a digit after `.`");
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            integer = false;
            self.at += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.at += 1;
            }
            if digits(self) == 0 {
                return self.fail("expected a digit in the exponent");
            }
        }
        let literal = &self.text[start..self.at];
        if integer
            && let Ok(n) = literal.parse::<i64>()
            && (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&n)
        {
            return Ok(Value::Int(n));
        }
        // Rust's `f64` parse rounds to the nearest double, as JavaScript does; out of range it
        // gives an infinity, as `JSON.parse("1e400")` does.
        Ok(Value::Real(literal.parse().expect("a JSON number literal")))
    }
}

/// A string being read: plain text until an escape gives a surrogate, then code units.
#[derive(Default)]
struct Units {
    text: String,
    units: Option<Vec<u16>>,
}

impl Units {
    fn push_str(&mut self, text: &str) {
        match &mut self.units {
            Some(units) => units.extend(text.encode_utf16()),
            None => self.text.push_str(text),
        }
    }

    fn push_unit(&mut self, unit: u16) {
        if self.units.is_none() {
            if let Some(c) = char::from_u32(u32::from(unit)) {
                self.text.push(c);
                return;
            }
            self.units = Some(self.text.encode_utf16().collect());
        }
        self.units.as_mut().expect("set above").push(unit);
    }

    /// An escaped pair (`😀`) joins into one character here.
    fn finish(self) -> JsString {
        match self.units {
            Some(units) => JsString::from_utf16(units),
            None => JsString::from(self.text),
        }
    }
}

#[cfg(test)]
#[path = "parse_tests.rs"]
mod tests;
