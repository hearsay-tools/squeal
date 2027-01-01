//! Add to a few entries of a large shared map without a decode of the rest.
//! One project's map can have 29 MB, and a merge holds the main lock (032-546).
use super::sets::{Entries, Family};
use squeal_json::{Value, parse, quote};
use squeal_keys::js::compare_utf16;
use std::{
    collections::{BTreeSet, HashMap},
    io,
    ops::Range,
};

/// The stored text of a map as `Family::encode` and JSON.stringify write it:
/// names with arrays of strings, no white space.
pub(super) struct Map<'a> {
    raw: &'a str,
    /// The value of each wanted name that is stored.
    found: HashMap<&'a str, Range<usize>>,
    /// Where each other wanted name goes.
    place: HashMap<&'a str, usize>,
}

impl<'a> Map<'a> {
    /// `None` for any other text: decode all of it, to accept or refuse it.
    pub fn read(
        family: Family,
        raw: &'a str,
        wanted: impl Iterator<Item = &'a str>,
    ) -> Option<Self> {
        let mut wanted: Vec<_> = wanted.collect();
        wanted.sort_unstable_by(|a, b| compare_utf16(a, b));
        let mut map = Self {
            raw,
            found: HashMap::new(),
            place: HashMap::new(),
        };
        let text = raw.as_bytes();
        let mut at = 1;
        let mut next = wanted.into_iter().peekable();
        let mut last: Option<String> = None;
        if !family.any_name() || text.first() != Some(&b'{') {
            return None;
        }
        while text.get(at) == Some(&b'"') {
            let end = string(text, at)?;
            let name = match &raw[at + 1..end - 1] {
                plain if !plain.contains('\\') => plain.to_owned(),
                _ => parse(&raw[at..end]).ok()?.as_str()?.to_owned(),
            };
            // Without the order, a later entry could have the same name.
            if last.is_some_and(|last| compare_utf16(&last, &name).is_ge()) {
                return None;
            }
            let value = end + 1..array(text, end + 1)?;
            if text[end] != b':' {
                return None;
            }
            while let Some(missing) = next.next_if(|w| compare_utf16(w, &name).is_lt()) {
                map.place.insert(missing, at);
            }
            if let Some(name) = next.next_if_eq(&name.as_str()) {
                map.found.insert(name, value.clone());
            }
            last = Some(name);
            at = value.end + 1;
            match text.get(value.end) {
                Some(b',') if text.get(at) == Some(&b'"') => (),
                Some(b'}') => break,
                _ => return None,
            }
        }
        if raw != "{}" && (last.is_none() || at != text.len()) {
            return None;
        }
        map.place.extend(next.map(|w| (w, text.len() - 1)));
        Some(map)
    }

    /// Only the wanted entries.
    pub fn decode(&self, family: Family) -> io::Result<Entries> {
        let mut part = String::from("{");
        for (name, value) in &self.found {
            if part.len() > 1 {
                part.push(',');
            }
            part.push_str(&quote(name));
            part.push(':');
            part.push_str(&self.raw[value.clone()]);
        }
        part.push('}');
        family.decode(&part)
    }

    /// The whole text again, with `entries` for the names in `changed`.
    pub fn encode(&self, mut entries: Entries, changed: &BTreeSet<&'a str>) -> String {
        let mut edits: Vec<_> = changed
            .iter()
            .map(|&name| {
                let value = Value::from(entries.remove(name).unwrap_or_default());
                let value = squeal_json::to_string(&value);
                match self.found.get(name) {
                    Some(range) => (range.clone(), name, value),
                    None => {
                        let at = self.place[name];
                        (at..at, name, format!("{}:{value}", quote(name)))
                    }
                }
            })
            .collect();
        edits.sort_unstable_by(|a, b| {
            (a.0.start.cmp(&b.0.start)).then_with(|| compare_utf16(a.1, b.1))
        });
        let mut out = String::with_capacity(self.raw.len() + 1024);
        let mut at = 0;
        for (range, _, value) in edits {
            out.push_str(&self.raw[at..range.start]);
            let close = range.start == self.raw.len() - 1;
            if range.is_empty() && close && !out.ends_with('{') {
                out.push(',');
            }
            out.push_str(&value);
            if range.is_empty() && !close {
                out.push(',');
            }
            at = range.end;
        }
        out.push_str(&self.raw[at..]);
        out
    }
}

/// The text of a map without the paths of which `gone` says so for a name.
/// `None` for any text that is not as a map is written.
pub(crate) fn without<'a>(
    raw: &'a str,
    mut gone: impl FnMut(&'a str) -> Option<Box<dyn Fn(&str) -> bool + 'a>>,
) -> Option<String> {
    let text = raw.as_bytes();
    if raw == "{}" {
        return Some(raw.into());
    }
    let mut out = String::with_capacity(raw.len() / 4);
    let mut at = 0;
    while matches!((text.get(at)?, at), (b'{', 0) | (b',', 1..)) {
        let end = string(text, at + 1)?;
        let close = array(text, end + 1)?;
        if text[end] != b':' {
            return None;
        }
        out.push_str(&raw[at..end + 2]);
        // An escape is rare. Such a name stays.
        let plain = |range: &str| !range.contains('\\');
        let name = &raw[at + 2..end - 1];
        let gone = plain(name).then(|| gone(name)).flatten();
        let mut from = end + 2;
        while from < close - 1 {
            let to = string(text, from)?;
            let path = &raw[from + 1..to - 1];
            if !(gone.as_ref()).is_some_and(|gone| plain(path) && gone(path)) {
                if !out.ends_with('[') {
                    out.push(',');
                }
                out.push_str(&raw[from..to]);
            }
            from = to + 1;
        }
        out.push(']');
        at = close;
    }
    (&raw[at..] == "}").then(|| {
        out.push('}');
        out
    })
}

/// The text of a map with other paths for some. `change` gets a name and its
/// paths, and says all that the entry has from now on, `None` for no change.
/// `None` for any text that is not as a map is written.
pub(super) fn changed<'a>(
    raw: &'a str,
    mut change: impl FnMut(&'a str, &[&'a str]) -> Option<Vec<&'a str>>,
) -> Option<String> {
    let text = raw.as_bytes();
    if raw == "{}" {
        return Some(raw.into());
    }
    let mut out = String::with_capacity(raw.len() / 4);
    let (mut at, mut paths) = (0, vec![]);
    while matches!((text.get(at)?, at), (b'{', 0) | (b',', 1..)) {
        let end = string(text, at + 1)?;
        let close = array(text, end + 1)?;
        if text[end] != b':' {
            return None;
        }
        let entry = &raw[end + 2..close - 1];
        paths.clear();
        let mut from = end + 2;
        while from < close - 1 {
            let to = string(text, from)?;
            paths.push(&raw[from + 1..to - 1]);
            from = to + 1;
        }
        out.push_str(&raw[at..end + 2]);
        // An escape is rare. Such an entry stays.
        let name = &raw[at + 2..end - 1];
        let plain = !name.contains('\\') && !entry.contains('\\');
        match plain.then(|| change(name, &paths)).flatten() {
            Some(mut paths) => {
                paths.sort_unstable_by(|a, b| compare_utf16(a, b));
                paths.dedup();
                for (n, path) in paths.iter().enumerate() {
                    out.push_str(if n == 0 { "\"" } else { ",\"" });
                    out.push_str(path);
                    out.push('"');
                }
            }
            None => out.push_str(entry),
        }
        out.push(']');
        at = close;
    }
    (&raw[at..] == "}").then(|| {
        out.push('}');
        out
    })
}

/// The end of the string that starts at `at`.
fn string(text: &[u8], mut at: usize) -> Option<usize> {
    if text.get(at) != Some(&b'"') {
        return None;
    }
    at += 1;
    loop {
        match text.get(at)? {
            b'"' => return Some(at + 1),
            // JSON.stringify escapes so only what is rare or malformed here.
            b'\\' if text.get(at + 1) != Some(&b'u') => at += 2,
            b'\\' => return None,
            0..0x20 => return None,
            _ => at += 1,
        }
    }
}

/// The end of the array of strings that starts at `at`.
fn array(text: &[u8], mut at: usize) -> Option<usize> {
    if text.get(at) != Some(&b'[') {
        return None;
    }
    if text.get(at + 1) == Some(&b']') {
        return Some(at + 2);
    }
    loop {
        at = string(text, at + 1)?;
        match text.get(at)? {
            b',' => (),
            b']' => return Some(at + 1),
            _ => return None,
        }
    }
}
