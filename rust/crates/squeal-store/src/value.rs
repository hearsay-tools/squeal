//! A stored value with its SQLite storage class, and a row of them by column name.

use std::sync::Arc;

use rusqlite::types::ValueRef;

/// A value as SQLite stores it: its storage class decides the variant, so an INTEGER column's
/// `5` and a REAL column's `5.0` stay apart. TEXT that is not UTF-8 is read lossily, as Node's
/// `node:sqlite` reads it.
#[derive(Debug, Clone, PartialEq)]
pub enum Stored {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

impl Stored {
    pub(crate) fn from_ref(value: ValueRef<'_>) -> Self {
        match value {
            ValueRef::Null => Stored::Null,
            ValueRef::Integer(n) => Stored::Integer(n),
            ValueRef::Real(x) => Stored::Real(x),
            ValueRef::Text(bytes) => Stored::Text(String::from_utf8_lossy(bytes).into_owned()),
            ValueRef::Blob(bytes) => Stored::Blob(bytes.to_vec()),
        }
    }

    pub fn as_integer(&self) -> Option<i64> {
        match self {
            Stored::Integer(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_text(&self) -> Option<&str> {
        match self {
            Stored::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn as_blob(&self) -> Option<&[u8]> {
        match self {
            Stored::Blob(bytes) => Some(bytes),
            _ => None,
        }
    }
}

/// One selected row: the values of the columns asked for, in that order.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub(crate) columns: Arc<[String]>,
    pub(crate) values: Vec<Stored>,
}

impl Row {
    /// The value of `column`, `None` when it was not selected.
    pub fn get(&self, column: &str) -> Option<&Stored> {
        let at = self.columns.iter().position(|c| c == column)?;
        self.values.get(at)
    }

    /// The selected columns and their values, in select order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Stored)> {
        self.columns.iter().map(String::as_str).zip(&self.values)
    }
}
