//! Reading JSON text that V8's scanner has already accepted (`crate::v8_json`), without building
//! a tree: no recursion, so any nesting `JSON.parse` takes is read, and nothing deep is dropped.
//!
//! A value is its byte offset in the text. [`Cursor::end`] finds where it stops by counting
//! brackets outside strings, so a skip costs one pass and no memory. An object's members come
//! as `JSON.parse` leaves them ([`Cursor::members`]): a repeated name keeps its first place and
//! its last value, and array-index names come first in ascending order, as `Object.entries` and
//! `JSON.stringify` enumerate them. A scalar is a [`Value`] through `squeal_json::parse` of its
//! own text, so numbers and strings keep `JSON.parse`'s exact values.

use std::collections::HashMap;

use squeal_json::{JsString, Value};

/// What a value is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    Object,
    Array,
    Scalar,
}

/// Valid JSON text, and optionally each container's end ([`Cursor::with_ends`]).
pub(super) struct Cursor<'a> {
    text: &'a [u8],
    source: &'a str,
    /// `(open, end)` of every container in one value, by `open`: a skip is a lookup.
    ends: Vec<(usize, usize)>,
}

impl<'a> Cursor<'a> {
    pub(super) fn new(source: &'a str) -> Self {
        Self {
            text: source.as_bytes(),
            source,
            ends: Vec::new(),
        }
    }

    /// A cursor that skips each container of the value at `at` by lookup, for a reader that
    /// visits every level of it: without the table, a chain `n` deep costs `n` squared. One pass
    /// and two words per container.
    pub(super) fn with_ends(source: &'a str, at: usize) -> Self {
        let mut cursor = Self::new(source);
        let mut open: Vec<usize> = Vec::new();
        let mut i = at;
        loop {
            match cursor.text[i] {
                b'"' => i = cursor.string_end(i) - 1,
                b'[' | b'{' => {
                    open.push(cursor.ends.len());
                    cursor.ends.push((i, 0));
                }
                b']' | b'}' => {
                    let slot = open.pop().expect("brackets match in valid JSON");
                    cursor.ends[slot].1 = i + 1;
                    if open.is_empty() {
                        break;
                    }
                }
                _ if open.is_empty() => break,
                _ => {}
            }
            i += 1;
        }
        cursor
    }

    pub(super) fn source(&self) -> &'a str {
        self.source
    }

    pub(super) fn space(&self, mut at: usize) -> usize {
        while matches!(self.text.get(at), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            at += 1;
        }
        at
    }

    pub(super) fn kind(&self, at: usize) -> Kind {
        match self.text[at] {
            b'{' => Kind::Object,
            b'[' => Kind::Array,
            _ => Kind::Scalar,
        }
    }

    /// Just past the value at `at`.
    pub(super) fn end(&self, at: usize) -> usize {
        match self.text[at] {
            b'"' => self.string_end(at),
            b'[' | b'{' => match self.ends.binary_search_by_key(&at, |(open, _)| *open) {
                Ok(slot) => self.ends[slot].1,
                Err(_) => self.container_end(at),
            },
            _ => {
                let rest = &self.text[at..];
                at + rest
                    .iter()
                    .position(|b| matches!(b, b',' | b']' | b'}' | b' ' | b'\t' | b'\n' | b'\r'))
                    .unwrap_or(rest.len())
            }
        }
    }

    /// Past the closing quote of the string opening at `at`.
    fn string_end(&self, at: usize) -> usize {
        let mut i = at + 1;
        loop {
            match self.text[i] {
                b'"' => return i + 1,
                b'\\' => i += 2,
                _ => i += 1,
            }
        }
    }

    fn container_end(&self, at: usize) -> usize {
        let mut depth = 0usize;
        let mut i = at;
        loop {
            match self.text[i] {
                b'"' => {
                    i = self.string_end(i);
                    continue;
                }
                b'[' | b'{' => depth += 1,
                b']' | b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return i + 1;
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }

    /// The scalar at `at` as `JSON.parse` gives it.
    pub(super) fn scalar(&self, at: usize) -> Value {
        // The scanner accepted the whole text, so this slice is one JSON scalar.
        squeal_json::parse(&self.source[at..self.end(at)]).unwrap_or(Value::Null)
    }

    /// The string at `at`, decoded.
    fn name(&self, at: usize) -> JsString {
        let end = self.string_end(at);
        let inner = &self.source[at + 1..end - 1];
        if !inner.contains('\\') {
            return JsString::from(inner);
        }
        match squeal_json::parse(&self.source[at..end]) {
            Ok(Value::String(name)) => name,
            _ => JsString::from(inner),
        }
    }

    /// The items of the array at `at`, in order.
    pub(super) fn items(&self, at: usize) -> Vec<usize> {
        let mut out = Vec::new();
        self.each(at, |_, value| out.push(value));
        out
    }

    /// The members of the object at `at` as `JSON.parse` keeps them, in `Object.entries` order:
    /// a repeated name in its first place with its last value, array indices first.
    pub(super) fn members(&self, at: usize) -> Vec<(JsString, usize)> {
        let mut out: Vec<(JsString, usize)> = Vec::new();
        let mut places: HashMap<JsString, usize> = HashMap::new();
        self.each(at, |name, value| {
            let name = name.expect("an object member has a name");
            match places.get(&name) {
                Some(&place) => out[place].1 = value,
                None => {
                    places.insert(name.clone(), out.len());
                    out.push((name, value));
                }
            }
        });
        // Stable: equal keys (the named ones) keep their order.
        out.sort_by_key(|(name, _)| array_index(name).map_or((1, 0), |i| (0, i)));
        out
    }

    /// Calls `visit` with each member's name (`None` in an array) and value offset.
    fn each(&self, at: usize, mut visit: impl FnMut(Option<JsString>, usize)) {
        let object = self.text[at] == b'{';
        let mut i = self.space(at + 1);
        if matches!(self.text[i], b']' | b'}') {
            return;
        }
        loop {
            let name = object.then(|| {
                let name = self.name(i);
                i = self.space(self.string_end(i));
                i = self.space(i + 1); // the colon
                name
            });
            visit(name, i);
            i = self.space(self.end(i));
            if self.text[i] != b',' {
                return;
            }
            i = self.space(i + 1);
        }
    }
}

/// `key` as an array index (ECMA-262 6.1.7): a canonical decimal integer below 2^32 - 1.
fn array_index(key: &JsString) -> Option<u32> {
    let key = key.as_str()?;
    if key.is_empty() || !key.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if key.len() > 1 && key.starts_with('0') {
        return None;
    }
    key.parse::<u32>().ok().filter(|index| *index != u32::MAX)
}
