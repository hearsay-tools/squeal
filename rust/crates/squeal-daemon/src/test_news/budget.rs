//! Charge borrowed SQLite cells before copying them. Hash row boundaries,
//! types and lengths as well as payloads for immediate transaction checks.
pub(super) use crate::sql_budget::CHECKS;
pub(crate) use crate::sql_budget::FILES;
use crate::sql_budget::{ROWS, SqlBudget};
use rusqlite::{Error, Result, Row, Transaction};
use sha2::{Digest, Sha256};
use squeal_json::{Value, parse};
use std::{cell::Cell, time::Instant};

pub(crate) struct Budget {
    hash: Sha256,
    budget: SqlBudget,
    recording: Option<Rows>,
    /// The caller compares the walks itself: `hook_read::owner`'s mark.
    pub(super) marked: bool,
    by: Option<Instant>,
}

thread_local! {
    static BY: Cell<Option<Instant>> = const { Cell::new(None) };
    /// The time of every limited read on this thread is over.
    #[cfg(test)]
    pub(crate) static LATE: Cell<bool> = const { Cell::new(false) };
}

fn over(by: Option<Instant>) -> bool {
    #[cfg(test)]
    if LATE.get() {
        return by.is_some();
    }
    by.is_some_and(|by| Instant::now() >= by)
}

/// A read that has no use after `by`, and refuses its rows from then on:
/// `None`. Without `by` it is not limited.
pub(crate) fn within<T>(
    by: Option<Instant>,
    read: impl FnOnce() -> Result<T>,
) -> Result<Option<T>> {
    struct Reset(Option<Instant>);
    impl Drop for Reset {
        fn drop(&mut self) {
            BY.set(self.0);
        }
    }
    let _reset = Reset(BY.replace(by));
    match read() {
        _ if over(by) => Ok(None),
        read => read.map(Some),
    }
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            hash: Sha256::new(),
            budget: SqlBudget::guard(ROWS),
            recording: None,
            marked: false,
            by: BY.get(),
        }
    }
}

impl Budget {
    pub fn finish(self) -> [u8; 32] {
        self.hash.finalize().into()
    }
    pub fn so_far(&self) -> [u8; 32] {
        self.hash.clone().finalize().into()
    }
    pub fn charge(&mut self, n: usize) -> Result<()> {
        self.budget.charge(n)
    }
    pub fn row(&mut self, row: &Row<'_>) -> Result<()> {
        if over(self.by) {
            return Err(Error::InvalidQuery);
        }
        let Some(rows) = &mut self.recording else {
            return self.budget.row(&mut self.hash, row);
        };
        let before = self.budget.remaining();
        self.budget.feed(row, |chunk| {
            self.hash.update(chunk);
            rows.bytes.extend_from_slice(chunk);
        })?;
        rows.text += before - self.budget.remaining();
        rows.count += 1;
        Ok(())
    }

    /// The walk of a failing file as last listed, maybe by a peer.
    pub(super) fn walk(&mut self, row: &Row<'_>) -> Result<()> {
        if self.marked {
            return self.budget.feed(row, |_| ());
        }
        self.row(row)
    }

    /// Only for a consecutive run of row() calls with no other charges.
    pub(super) fn record<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<(T, Rows)> {
        self.recording = Some(Rows::default());
        let value = f(self);
        let rows = self.recording.take().unwrap();
        Ok((value?, rows))
    }

    // Range order is JSON byte order, not file order. Charge each borrowed
    // witness before buffering it. Replay just its two TEXT cells after the
    // corresponding inventory row (see witness_order_matches_point_reads).
    pub(crate) fn defer(&mut self, row: &Row<'_>) -> Result<()> {
        self.budget.row(&mut Sha256::new(), row)
    }

    pub(super) fn replay_witness(&mut self, key: &str, value: &str) -> Result<()> {
        self.budget.begin_row()?;
        self.charge(key.len() + value.len())?;
        self.witness(key, value);
        Ok(())
    }
    pub(crate) fn witness(&mut self, key: &str, value: &str) {
        self.hash.update(b"R");
        for text in [key, value] {
            self.hash.update(b"T");
            self.hash.update(text.len().to_le_bytes());
            self.hash.update(text);
        }
    }

    pub fn meta(&mut self, tx: &Transaction<'_>, key: &str) -> Result<Value> {
        let mut q = tx.prepare("SELECT key,value FROM meta WHERE key=?")?;
        let mut rows = q.query([key])?;
        let Some(row) = rows.next()? else {
            return Ok(Value::Null);
        };
        self.row(row)?;
        parse(row.get_ref(1)?.as_str()?).map_err(|_| Error::InvalidQuery)
    }
}

/// Exactly one borrowed SQL row, charged before copying. The inventory's
/// final INTEGER is the only cell a revision-only publication rewrites.
pub(super) struct Feed {
    bytes: Box<[u8]>,
    text: usize,
}
impl Feed {
    pub fn capture(limit: &mut SqlBudget, row: &Row<'_>) -> Result<Self> {
        let before = limit.remaining();
        let mut bytes = Vec::new();
        limit.feed(row, |chunk| bytes.extend_from_slice(chunk))?;
        Ok(Self {
            bytes: bytes.into_boxed_slice(),
            text: before - limit.remaining(),
        })
    }
    pub fn replay(&self, b: &mut Budget, revision: Option<i64>) -> Result<()> {
        b.budget.begin_row()?;
        b.charge(self.text)?;
        if let Some(rev) = revision {
            let end = self.bytes.len() - 8;
            debug_assert_eq!(self.bytes[end - 1], b'I');
            b.hash.update(&self.bytes[..end]);
            b.hash.update(rev.to_le_bytes());
        } else {
            b.hash.update(&self.bytes);
        }
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Rows {
    bytes: Vec<u8>,
    count: usize,
    text: usize,
}
impl Rows {
    pub fn replay(&self, b: &mut Budget) -> Result<()> {
        for _ in 0..self.count {
            b.budget.begin_row()?;
        }
        b.charge(self.text)?;
        b.hash.update(&self.bytes);
        Ok(())
    }
}
