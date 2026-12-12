//! `ProcessTable`: TypeScript's `Map<number, ProcessRow>`, rows in insertion order.

use std::collections::HashMap;

use crate::types::ProcessRow;

/// Rows by pid, in the order TypeScript's `Map` holds them: setting a pid again replaces its
/// row and keeps its place. Keys compare as `SameValueZero`: `-0` is `0`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProcessTable {
    rows: Vec<ProcessRow>,
    index: HashMap<u64, usize>,
}

/// A `Map` key: `-0` as `0`, every `NaN` as one.
pub(crate) fn key(pid: f64) -> u64 {
    if pid == 0.0 {
        0
    } else if pid.is_nan() {
        f64::NAN.to_bits()
    } else {
        pid.to_bits()
    }
}

impl ProcessTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// `table.set(row.pid, row)`.
    pub fn insert(&mut self, row: ProcessRow) {
        match self.index.get(&key(row.pid)) {
            Some(&at) => self.rows[at] = row,
            None => {
                self.index.insert(key(row.pid), self.rows.len());
                self.rows.push(row);
            }
        }
    }

    pub fn get(&self, pid: f64) -> Option<&ProcessRow> {
        self.index.get(&key(pid)).map(|&at| &self.rows[at])
    }

    pub fn contains(&self, pid: f64) -> bool {
        self.index.contains_key(&key(pid))
    }

    /// The rows in `Map` order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &ProcessRow> {
        self.rows.iter()
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

impl FromIterator<ProcessRow> for ProcessTable {
    fn from_iter<I: IntoIterator<Item = ProcessRow>>(rows: I) -> Self {
        let mut table = ProcessTable::new();
        for row in rows {
            table.insert(row);
        }
        table
    }
}
