//! Bound the missing-main Stop reads at the cells we copy. Ordinary delivery
//! and registration keep their existing behavior and use the same queries.
use rusqlite::{Connection, Error, OptionalExtension, Result, Row, types::ValueRef};
use sha2::{Digest, Sha256};
use squeal_json::{Value, parse};

pub(super) struct Budget {
    digest: Option<Sha256>,
    rows: usize,
    bytes: usize,
}

impl Budget {
    pub fn stop() -> Self {
        Self {
            digest: Some(Sha256::new()),
            rows: 16_384,
            bytes: 8 * 1024 * 1024,
        }
    }

    pub fn ordinary() -> Self {
        Self {
            digest: None,
            rows: usize::MAX,
            bytes: usize::MAX,
        }
    }

    pub fn bounded(&self) -> bool {
        self.digest.is_some()
    }

    pub fn finish(self) -> [u8; 32] {
        self.digest.expect("Stop budget").finalize().into()
    }

    pub fn row(&mut self, row: &Row<'_>) -> Result<()> {
        if self.rows == usize::MAX {
            return Ok(());
        }
        self.rows = self.rows.checked_sub(1).ok_or(Error::InvalidQuery)?;
        for i in 0..row.as_ref().column_count() {
            if let ValueRef::Text(s) = row.get_ref(i)? {
                self.charge(s.len())?;
            }
        }
        // Frame every cell, not just the rendered first five or failed views.
        let hash = self.digest.as_mut().expect("Stop budget");
        hash.update(b"R");
        for i in 0..row.as_ref().column_count() {
            match row.get_ref(i)? {
                ValueRef::Null => hash.update(b"N"),
                ValueRef::Integer(n) => {
                    hash.update(b"I");
                    hash.update(n.to_le_bytes());
                }
                ValueRef::Real(n) => {
                    hash.update(b"F");
                    hash.update(n.to_le_bytes());
                }
                ValueRef::Text(s) => {
                    hash.update(b"T");
                    hash.update(s.len().to_le_bytes());
                    hash.update(s);
                }
                ValueRef::Blob(_) => return Err(Error::InvalidQuery),
            }
        }
        Ok(())
    }

    fn charge(&mut self, n: usize) -> Result<()> {
        self.bytes = self.bytes.checked_sub(n).ok_or(Error::InvalidQuery)?;
        Ok(())
    }

    pub fn meta(&mut self, db: &Connection, key: &str) -> Result<Option<String>> {
        let raw = db
            .query_row("SELECT value FROM meta WHERE key=?", [key], |r| {
                let text = r.get_ref(0)?.as_str()?;
                self.charge(text.len())?;
                Ok(text.to_owned())
            })
            .optional()?;
        if let Some(hash) = &mut self.digest {
            hash.update(b"M");
            hash.update(key.len().to_le_bytes());
            hash.update(key);
            if let Some(text) = &raw {
                hash.update(b"T");
                hash.update(text.len().to_le_bytes());
                hash.update(text);
            } else {
                hash.update(b"N");
            }
        }
        Ok(raw)
    }

    pub fn json(&mut self, db: &Connection, key: &str) -> Result<Value> {
        Ok(self
            .meta(db, key)?
            .and_then(|s| parse(&s).ok())
            .unwrap_or(Value::Null))
    }
}
