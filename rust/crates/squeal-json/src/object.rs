//! A JSON object in JavaScript's own property order.

use crate::{JsString, Value};
use std::collections::{HashMap, hash_map::Entry};

/// An object's entries in the order JavaScript enumerates an ordinary object's own properties
/// (ECMA-262 `OrdinaryOwnPropertyKeys`): array-index keys (`"0"` to `"4294967294"`, no leading
/// zero) first in ascending numeric order, then every other key in insertion order. Inserting an
/// existing key replaces its value in place. So `{"b":1,"10":2,"2":3}` enumerates `2`, `10`, `b`,
/// as `JSON.stringify(JSON.parse(...))` prints it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Object {
    entries: Vec<(JsString, Value)>,
}

impl Object {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets `key` to `value`: a new key takes its place in property order; a key already there
    /// keeps its place.
    pub fn insert(&mut self, key: impl Into<JsString>, value: impl Into<Value>) {
        let key = key.into();
        let value = value.into();
        if let Some(entry) = self.entries.iter_mut().find(|(k, _)| *k == key) {
            entry.1 = value;
            return;
        }
        let at = match array_index(&key) {
            Some(index) => self
                .entries
                .iter()
                .position(|(k, _)| array_index(k).is_none_or(|other| other > index))
                .unwrap_or(self.entries.len()),
            None => self.entries.len(),
        };
        self.entries.insert(at, (key, value));
    }

    /// Builds an object from entries whose keys are unique, in insertion order.
    pub(crate) fn from_unique(entries: Vec<(JsString, Value)>) -> Self {
        let (mut indexed, named): (Vec<_>, Vec<_>) = entries
            .into_iter()
            .partition(|(k, _)| array_index(k).is_some());
        indexed.sort_by_key(|(k, _)| array_index(k));
        indexed.extend(named);
        Self { entries: indexed }
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// The entries in property order; a key may hold a lone surrogate.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&JsString, &Value)> {
        self.entries.iter().map(|(k, v)| (k, v))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl<K: Into<JsString>, V: Into<Value>> FromIterator<(K, V)> for Object {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(iter: I) -> Self {
        let mut iter = iter.into_iter().fuse();
        let mut object = Object::new();
        // Most objects are tiny. Bound their scans by the number of distinct keys, without
        // allocating an index or trusting a size hint (which may be absent or very loose).
        for (key, value) in iter.by_ref() {
            object.insert(key, value);
            if object.len() == 128 {
                break;
            }
        }
        let Some(first) = iter.next() else {
            return object;
        };

        // The index exists only while collecting. Keep first positions and replace values
        // in place, then normalize numeric keys once rather than shifting on every insert.
        let mut entries = object.entries;
        let mut places: HashMap<JsString, usize> = entries
            .iter()
            .enumerate()
            .map(|(i, (key, _))| (key.clone(), i))
            .collect();
        for (key, value) in std::iter::once(first).chain(iter) {
            let key = key.into();
            let value = value.into();
            match places.entry(key) {
                Entry::Occupied(place) => entries[*place.get()].1 = value,
                Entry::Vacant(place) => {
                    let key = place.key().clone();
                    place.insert(entries.len());
                    entries.push((key, value));
                }
            }
        }
        drop(places);
        Self::from_unique(entries)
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

#[cfg(test)]
mod tests {
    use super::Object;
    use crate::{JsString, Value, parse, to_string};

    #[test]
    fn collection_matches_insert_across_bulk_boundary() {
        for n in [0, 1, 3, 8, 16, 31, 32, 33, 64, 127, 128, 129, 256, 1_000] {
            let mut entries: Vec<(JsString, Value)> = (0..n)
                .map(|i| (format!("path/{i}").into(), Value::Int(i)))
                .collect();
            // Both sides of the bulk boundary, mixed with canonical/noncanonical indices,
            // empty keys, well-formed UTF-16 and two distinct lone surrogates.
            for key in [
                "z",
                "a",
                "10",
                "2",
                "0",
                "01",
                "4294967294",
                "4294967295",
                "",
                "-1",
            ] {
                entries.push((key.into(), Value::Null));
            }
            entries.push((JsString::from_utf16(vec![0xd800]), Value::Bool(false)));
            entries.push((JsString::from_utf16(vec![0xdc00]), Value::Bool(false)));
            entries.push((JsString::from_utf16(vec![0x61]), Value::Bool(false)));
            // Every duplicate replaces its value without moving its first position.
            entries.extend(
                entries
                    .clone()
                    .into_iter()
                    .rev()
                    .map(|(key, _)| (key, Value::Bool(true))),
            );
            let mut expected = Object::new();
            for (key, value) in entries.clone() {
                expected.insert(key, value);
            }
            let collected: Object = entries.clone().into_iter().collect();
            assert_eq!(collected, expected, "exact-size input of {n} paths");
            let mut unknown = entries.into_iter();
            let collected: Object = std::iter::from_fn(|| unknown.next()).collect();
            assert_eq!(collected, expected, "unknown-size input of {n} paths");
            let value = Value::Object(collected);
            assert_eq!(parse(&to_string(&value)).unwrap(), value);
        }
    }

    #[test]
    fn collection_uses_actual_entries_not_iterator_upper_bound() {
        let entries = [("a", 1), ("b", 2), ("a", 3)];
        // A loose upper bound must not trigger a huge allocation.
        let collected: Object = (0..usize::MAX)
            .map_while(|i| entries.get(i).copied())
            .collect();
        assert_eq!(to_string(&Value::Object(collected)), r#"{"a":3,"b":2}"#);
    }

    #[test]
    fn collection_stops_at_first_none() {
        let mut items = [Some(("a", 1)), None, Some(("b", 2))].into_iter();
        let collected: Object = std::iter::from_fn(|| items.next().flatten()).collect();
        assert_eq!(to_string(&Value::Object(collected)), r#"{"a":1}"#);
    }

    #[test]
    fn orders_array_index_keys_first_then_insertion_order() {
        // Node 26.13: JSON.stringify(JSON.parse('{"b":1,"10":2,"2":3,"01":4,"4294967295":5,
        // "4294967294":6,"b":7}')).
        let mut object = Object::new();
        for (key, value) in [
            ("b", 1),
            ("10", 2),
            ("2", 3),
            ("01", 4),
            ("4294967295", 5),
            ("4294967294", 6),
        ] {
            object.insert(key, Value::Int(value));
        }
        object.insert("b", Value::Int(7));
        assert_eq!(
            to_string(&Value::Object(object)),
            r#"{"2":3,"10":2,"4294967294":6,"b":7,"01":4,"4294967295":5}"#
        );
    }

    #[test]
    fn from_unique_orders_as_insert_does() {
        let entries = vec![
            ("z".into(), Value::Null),
            ("7".into(), Value::Null),
            ("a".into(), Value::Null),
            ("3".into(), Value::Null),
        ];
        let inserted: Object = entries.clone().into_iter().collect();
        assert_eq!(Object::from_unique(entries), inserted);
        let keys: Vec<&str> = inserted.iter().filter_map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["3", "7", "z", "a"]);
    }
}
