//! Reading a vector's `input`: its fields as Rust values.

use squeal_json::Value;
use std::collections::HashMap;

pub fn text<'a>(value: &'a Value, field: &str) -> &'a str {
    value[field]
        .as_str()
        .unwrap_or_else(|| panic!("{field} is a string in {value}"))
}

pub fn int(value: &Value, field: &str) -> i64 {
    value[field]
        .as_i64()
        .unwrap_or_else(|| panic!("{field} is an integer in {value}"))
}

pub fn texts(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("an array of strings: {value}"))
        .iter()
        .map(|item| item.as_str().expect("a string").to_owned())
        .collect()
}

/// A JSON object of strings as `(name, value)` pairs, in its order.
pub fn pairs(value: &Value) -> Vec<(String, String)> {
    value
        .as_object()
        .unwrap_or_else(|| panic!("an object: {value}"))
        .iter()
        .map(|(name, v)| {
            let name = name.as_str().expect("a well-formed name");
            (
                name.to_owned(),
                v.as_str().expect("a string value").to_owned(),
            )
        })
        .collect()
}

/// A `hashOf` table: a listed path's hash, `null` or unlisted for an absent file.
pub struct Table(HashMap<String, Option<String>>);

impl Table {
    pub fn of(value: &Value) -> Self {
        let map = value
            .as_object()
            .unwrap_or_else(|| panic!("a hash table: {value}"));
        Self(
            map.iter()
                .map(|(p, h)| {
                    let path = p.as_str().expect("a well-formed path").to_owned();
                    (path, h.as_str().map(str::to_owned))
                })
                .collect(),
        )
    }

    /// `hashTable(...)(path)`: `hashes[path] ?? null`.
    pub fn hash(&self, path: &str) -> Option<String> {
        self.0.get(path).cloned().flatten()
    }
}

/// Lowercase hex as bytes.
pub fn bytes(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex"))
        .collect()
}
