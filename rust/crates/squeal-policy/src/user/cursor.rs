//! Reading JSON text that V8's scanner has already accepted (`crate::v8_json`), without building
//! a tree: no recursion, so any nesting `JSON.parse` takes is read, and nothing deep is dropped.
//!
//! A value is its byte offset in the text. [`Cursor::end`] finds where it stops by counting
//! brackets outside strings, so a skip costs one pass and no memory. An object's members come
//! as `JSON.parse` leaves them ([`Cursor::members`]): a repeated name keeps its first place and
//! its last value, and array-index names come first in ascending order, as `Object.entries` and
//! `JSON.stringify` enumerate them. A scalar is a [`Value`] through `squeal_json::parse` of its
//! own text, so numbers and strings keep `JSON.parse`'s exact values. Should `squeal_json` ever
//! refuse a scalar or name the scanner accepted, the cursor records where ([`Cursor::new`]'s
//! `odd`) and the loader refuses the file rather than guess a value; `agreement_tests` pins
//! that the two accept the same scalars.
//!
//! Costs, for `n` bytes: a skip is one pass with a counter. [`Cursor::members`] sorts array-index
//! names (`O(k log k)` for `k` members) and hashes every name. With an end table a skip is a
//! binary search, so a quoted value costs `O(n log n)` at worst.

use std::cell::Cell;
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
    /// `(open, end)` of every container in one value, by `open`: a skip is a lookup. Offsets fit
    /// `u32`: the text is at most three bytes for each of `MAX_BYTES` (`super::source`).
    ends: Vec<(u32, u32)>,
    /// The first offset where `squeal_json` refused what the scanner accepted.
    odd: &'a Cell<Option<usize>>,
}

impl<'a> Cursor<'a> {
    /// A cursor over `source`, which V8's scanner accepted; `odd` records a disagreement.
    pub(super) fn new(source: &'a str, odd: &'a Cell<Option<usize>>) -> Self {
        Self {
            text: source.as_bytes(),
            source,
            ends: Vec::new(),
            odd,
        }
    }

    /// A cursor that skips each container of the value at `at` by lookup, for a reader that
    /// visits every level of it: without the table, a chain `n` deep costs `n` squared. One pass
    /// and 8 bytes per container, plus 4 per level open while it is built.
    pub(super) fn with_ends(&self, at: usize) -> Self {
        let mut cursor = Self::new(self.source, self.odd);
        let mut open: Vec<u32> = Vec::new();
        let mut i = at;
        loop {
            match cursor.text[i] {
                b'"' => i = cursor.string_end(i) - 1,
                b'[' | b'{' => {
                    open.push(cursor.ends.len() as u32);
                    cursor.ends.push((i as u32, 0));
                }
                b']' | b'}' => {
                    let Some(slot) = open.pop() else { break };
                    cursor.ends[slot as usize].1 = (i + 1) as u32;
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
            b'[' | b'{' => match self
                .ends
                .binary_search_by_key(&at, |(open, _)| *open as usize)
            {
                Ok(slot) => self.ends[slot].1 as usize,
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
        squeal_json::parse(&self.source[at..self.end(at)]).unwrap_or_else(|_| self.disagree(at))
    }

    /// Records the first disagreement; the loader refuses the file, so the value is never used.
    fn disagree(&self, at: usize) -> Value {
        if self.odd.get().is_none() {
            self.odd.set(Some(at));
        }
        Value::Null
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
            _ => {
                self.disagree(at);
                JsString::from(inner)
            }
        }
    }

    /// The first item of the array at `at`, or the first member's name of the object at `at`.
    pub(super) fn first(&self, at: usize) -> Option<usize> {
        let i = self.space(at + 1);
        (!matches!(self.text[i], b']' | b'}')).then_some(i)
    }

    /// The next item after the array item at `item`, or the next member's name after the member
    /// value at `item`.
    pub(super) fn after(&self, item: usize) -> Option<usize> {
        let i = self.space(self.end(item));
        (self.text[i] == b',').then(|| self.space(i + 1))
    }

    /// The decoded name of the member whose name is at `at`, and its value's offset.
    pub(super) fn member(&self, at: usize) -> (JsString, usize) {
        let colon = self.space(self.string_end(at));
        (self.name(at), self.space(colon + 1))
    }

    /// The object at `at` prints its members as written: no repeated name and no array index.
    pub(super) fn in_order(&self, at: usize) -> bool {
        let mut seen = std::collections::HashSet::new();
        let mut plain = true;
        self.each(at, |name, _| {
            let name = name.unwrap_or_default();
            plain &= array_index(&name).is_none() && seen.insert(name);
        });
        plain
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

/// Offset of a setting's value, following the last occurrence of each key.
/// The project file has already been parsed and is a JSON object.
pub(crate) fn setting(source: &str, section: &str, field: Option<(usize, &str)>) -> usize {
    let odd = Cell::new(None);
    let cursor = Cursor::new(source, &odd);
    let member = |at, key: &str| {
        cursor
            .members(at)
            .into_iter()
            .find(|(k, _)| k == key)
            .map(|(_, i)| i)
    };
    let root = cursor.space(0);
    let Some(at) = member(root, section) else {
        return root;
    };
    let Some((index, key)) = field else { return at };
    let mut item = cursor.first(at);
    for _ in 0..index {
        item = item.and_then(|i| cursor.after(i));
    }
    item.map_or(at, |i| member(i, key).unwrap_or(i))
}
