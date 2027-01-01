//! The ledger withdraws even unchanged keys before discovery. A Main epoch
//! cannot cross that commit. Instead remember the inputs to successful file
//! hashes on the writer thread. Re-read and compare every cell, in order,
//! including the run digest and exact witness. No database state is assumed.
use rusqlite::{Result, Row, Rows, types::ValueRef};
use std::{cell::RefCell, collections::HashMap};

const BYTES: usize = 8 << 20;
thread_local! {
    static LAST: RefCell<HashMap<String, Image>> = RefCell::default();
}

pub(crate) fn clear() {
    LAST.take();
}

pub(crate) struct Batch {
    previous: HashMap<String, Image>,
    next: HashMap<String, Image>,
    left: usize,
}

impl Batch {
    pub fn new() -> Self {
        Self {
            previous: LAST.take(),
            next: HashMap::new(),
            left: BYTES,
        }
    }
    pub fn finish(self) {
        LAST.set(self.next);
    }
    /// Keeps what it had for the files that it did not see.
    pub fn finish_beside(mut self) {
        for (name, image) in std::mem::take(&mut self.previous) {
            if !self.next.contains_key(&name) {
                self.save(name, image);
            }
        }
        self.finish();
    }
    /// A file that stands without another look.
    pub fn carry(&mut self, name: String) {
        if let Some(image) = self.previous.remove(&name) {
            self.save(name, image);
        }
    }
    pub fn take(&mut self, name: &str, value: &str) -> Option<Image> {
        self.previous.remove(name).filter(|e| e.witness == value)
    }
    pub fn save(&mut self, name: String, image: Image) {
        let size = name.len()
            + image.witness.len()
            + image.cells.capacity()
            + image.ids.capacity() * 8
            + image.run.len()
            + image.key.as_ref().map_or(0, String::len);
        if size <= self.left && self.next.len() < 2048 {
            self.left -= size;
            self.next.insert(name, image);
        }
    }
}

#[derive(Default)]
pub(crate) struct Image {
    pub run: String,
    pub sum: [u8; 32],
    pub witness: String,
    pub key: Option<String>,
    pub ids: Vec<i64>,
    cells: Vec<u8>,
}

// Compare exactly the typed input to the existing hash. Stream a replay
// against the captured bytes: no second row buffer or SQLite text copies.
fn cells(row: &Row<'_>, mut visit: impl FnMut(&[u8]) -> bool) -> Result<bool> {
    for i in 0..row.as_ref().column_count() {
        let ok = match row.get_ref(i)? {
            ValueRef::Null => visit(b"N"),
            ValueRef::Integer(n) => visit(b"I") && visit(&n.to_le_bytes()),
            ValueRef::Real(n) => visit(b"R") && visit(&n.to_le_bytes()),
            ValueRef::Text(s) => visit(b"T") && visit(&(s.len() as u64).to_le_bytes()) && visit(s),
            ValueRef::Blob(_) => false,
        };
        if !ok {
            return Ok(false);
        }
    }
    Ok(true)
}

impl Image {
    pub fn capture(&mut self, row: &Row<'_>) -> Result<bool> {
        if !cells(row, |chunk| {
            if chunk.len() > 64 * 1024 - self.cells.len() {
                return false;
            }
            self.cells.extend_from_slice(chunk);
            true
        })? {
            return Ok(false);
        }
        self.ids.push(row.get(0)?);
        Ok(true)
    }

    pub fn matches(&self, mut rows: Rows<'_>) -> Result<bool> {
        let mut left = self.cells.as_slice();
        while let Some(row) = rows.next()? {
            if !cells(row, |chunk| {
                let Some(rest) = left.strip_prefix(chunk) else {
                    return false;
                };
                left = rest;
                true
            })? {
                return Ok(false);
            }
        }
        Ok(left.is_empty())
    }
}

#[cfg(test)]
thread_local! {
    pub(crate) static REHASHES: std::cell::Cell<usize> = const {std::cell::Cell::new(0)};
}
