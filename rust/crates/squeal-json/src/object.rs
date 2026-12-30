//! A JSON object in JavaScript's own property order.

use crate::{JsString, Value};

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

    /// Like repeated `insert`, but check a large batch for unique keys once
    /// instead of searching the growing object on every insertion.
    pub fn from_entries(entries: Vec<(JsString, Value)>) -> Self {
        if entries.len() >= 32 {
            let mut seen = std::collections::HashSet::with_capacity(entries.len());
            if entries.iter().all(|(key, _)| seen.insert(key)) {
                return Self::from_unique(entries);
            }
        }
        entries.into_iter().collect()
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
        let mut object = Object::new();
        for (key, value) in iter {
            object.insert(key, value);
        }
        object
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
    use crate::{Value, to_string};

    #[test]
    fn bulk_entries_keep_property_order_and_replace_in_place() {
        use crate::JsString;

        let lone = JsString::from_utf16(vec![0xd800]);
        let mut entries: Vec<_> = (0..64)
            .map(|n| (JsString::from(format!("p{n}")), Value::Int(n)))
            .collect();
        entries.extend([
            ("10".into(), Value::Null),
            ("2".into(), Value::Int(2)),
            ("01".into(), Value::Null),
            (lone.clone(), Value::Int(3)),
            ("�".into(), Value::Int(4)),
        ]);
        for extra in [
            None,
            Some((lone, Value::Null)),
            Some(("10".into(), Value::Int(5))),
        ] {
            entries.extend(extra);
            let mut inserted = Object::new();
            for (key, value) in &entries {
                inserted.insert(key, value.clone());
            }
            assert_eq!(Object::from_entries(entries.clone()), inserted);
        }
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
