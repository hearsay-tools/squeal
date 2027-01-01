//! A JSON object in JavaScript's own property order.

use crate::{
    JsString, Value,
    places::{self, Places},
};

/// An object's entries in the order JavaScript enumerates an ordinary object's own properties
/// (ECMA-262 `OrdinaryOwnPropertyKeys`): array-index keys (`"0"` to `"4294967294"`, no leading
/// zero) first in ascending numeric order, then every other key in insertion order. Inserting an
/// existing key replaces its value in place. So `{"b":1,"10":2,"2":3}` enumerates `2`, `10`, `b`,
/// as `JSON.stringify(JSON.parse(...))` prints it.
#[derive(Clone, PartialEq)]
pub struct Object {
    entries: Entries,
}

/// An object may have a name for each file of a project, and be asked for each of them. So a
/// large one is searched by a table, which the first search makes (032-1355).
#[derive(Clone)]
enum Entries {
    Few(Vec<Entry>),
    /// In a box, so that no `Value` is larger for it.
    Many(Box<(Vec<Entry>, Places)>),
}
type Entry = (JsString, Value);
/// Up to so many names are compared one by one.
pub(crate) const FEW: usize = 32;

impl Entries {
    fn list(&self) -> &Vec<Entry> {
        match self {
            Self::Few(entries) => entries,
            Self::Many(many) => &many.0,
        }
    }
}
impl From<Vec<Entry>> for Entries {
    fn from(entries: Vec<Entry>) -> Self {
        if entries.len() <= FEW {
            Self::Few(entries)
        } else {
            Self::Many(Box::new((entries, Places::default())))
        }
    }
}
impl PartialEq for Entries {
    fn eq(&self, other: &Self) -> bool {
        self.list() == other.list()
    }
}

impl Default for Object {
    fn default() -> Self {
        Self {
            entries: Entries::Few(Vec::new()),
        }
    }
}
impl std::fmt::Debug for Object {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Object")
            .field("entries", self.entries.list())
            .finish()
    }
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
        let place = match &self.entries {
            Entries::Few(entries) => entries.iter().position(|(k, _)| *k == key),
            Entries::Many(many) => many.1.find(&many.0, places::hash_js(&key), |k| *k == key),
        };
        let entries = match &mut self.entries {
            Entries::Few(entries) => entries,
            Entries::Many(many) => &mut many.0,
        };
        if let Some(place) = place {
            entries[place].1 = value;
            return;
        }
        let at = match array_index(&key) {
            Some(index) => {
                entries.partition_point(|(k, _)| array_index(k).is_some_and(|other| other < index))
            }
            None => entries.len(),
        };
        entries.insert(at, (key, value));
        match &mut self.entries {
            Entries::Few(entries) if entries.len() > FEW => {
                self.entries = std::mem::take(entries).into();
            }
            Entries::Few(_) => {}
            Entries::Many(many) => many.1.inserted(&many.0, at),
        }
    }

    /// Builds an object from entries whose keys are unique, in insertion order.
    pub(crate) fn from_unique(entries: Vec<(JsString, Value)>) -> Self {
        if entries.iter().all(|(k, _)| array_index(k).is_none()) {
            return Self {
                entries: entries.into(),
            };
        }
        let (mut indexed, named): (Vec<_>, Vec<_>) = entries
            .into_iter()
            .partition(|(k, _)| array_index(k).is_some());
        indexed.sort_by_key(|(k, _)| array_index(k));
        indexed.extend(named);
        Self {
            entries: indexed.into(),
        }
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        let place = match &self.entries {
            Entries::Few(entries) => entries.iter().position(|(k, _)| k == key),
            Entries::Many(many) => many.1.find(&many.0, places::hash(key), |k| k == key),
        };
        place.map(|at| &self.entries.list()[at].1)
    }

    /// Takes the value of `key` and leaves `null` there, for one who needs nothing else of it.
    pub fn take(&mut self, key: &str) -> Option<Value> {
        let place = self.iter().position(|(k, _)| k == key)?;
        let entries = match &mut self.entries {
            Entries::Few(entries) => entries,
            Entries::Many(many) => &mut many.0,
        };
        Some(std::mem::replace(&mut entries[place].1, Value::Null))
    }

    /// The entries in property order; a key may hold a lone surrogate.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&JsString, &Value)> {
        self.entries.list().iter().map(|(k, v)| (k, v))
    }

    pub fn len(&self) -> usize {
        self.entries.list().len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.list().is_empty()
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
#[path = "object_tests.rs"]
mod tests;
