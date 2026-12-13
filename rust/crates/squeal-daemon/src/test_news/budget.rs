//! Charge borrowed SQLite cells before copying them. Hash row boundaries,
//! types and lengths as well as payloads for immediate transaction checks.
use rusqlite::{Error, Result, Row, Transaction, types::ValueRef};
use sha2::{Digest, Sha256};
use squeal_json::{Value, parse};

pub(super) const CHECKS: usize = 16384;
pub(super) const FILES: usize = 2048;
#[derive(Default)]
pub(super) struct Budget {
    hash: Sha256,
    bytes: usize,
    rows: usize,
}

impl Budget {
    pub fn finish(self) -> [u8; 32] {
        self.hash.finalize().into()
    }
    pub fn charge(&mut self, n: usize) -> Result<()> {
        self.bytes = self.bytes.saturating_add(n);
        if self.bytes > 8 * 1024 * 1024 {
            return Err(Error::InvalidQuery);
        }
        Ok(())
    }
    pub fn row(&mut self, row: &Row<'_>) -> Result<()> {
        self.rows += 1;
        if self.rows > 131072 {
            return Err(Error::InvalidQuery);
        }
        self.hash.update(b"R");
        for i in 0..row.as_ref().column_count() {
            match row.get_ref(i)? {
                ValueRef::Null => self.hash.update(b"N"),
                ValueRef::Integer(n) => {
                    self.hash.update(b"I");
                    self.hash.update(n.to_le_bytes());
                }
                ValueRef::Real(n) => {
                    self.hash.update(b"F");
                    self.hash.update(n.to_le_bytes());
                }
                ValueRef::Text(s) => {
                    self.charge(s.len())?;
                    self.hash.update(b"T");
                    self.hash.update(s.len().to_le_bytes());
                    self.hash.update(s);
                }
                ValueRef::Blob(_) => return Err(Error::InvalidQuery),
            }
        }
        Ok(())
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
