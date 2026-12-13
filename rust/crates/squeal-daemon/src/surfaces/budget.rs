//! Bound the missing-main Stop reads at the cells we copy. Ordinary delivery
//! and registration keep their existing behavior and use the same queries.
use rusqlite::{Connection, Error, OptionalExtension, Result, Row, types::ValueRef};
use squeal_json::{Value, parse};

pub(super) struct Budget {
    rows: usize,
    bytes: usize,
}

impl Budget {
    pub fn stop() -> Self {
        Self {
            rows: 16_384,
            bytes: 8 * 1024 * 1024,
        }
    }

    pub fn ordinary() -> Self {
        Self {
            rows: usize::MAX,
            bytes: usize::MAX,
        }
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
        Ok(())
    }

    fn charge(&mut self, n: usize) -> Result<()> {
        self.bytes = self.bytes.checked_sub(n).ok_or(Error::InvalidQuery)?;
        Ok(())
    }

    pub fn meta(&mut self, db: &Connection, key: &str) -> Result<Option<String>> {
        db.query_row("SELECT value FROM meta WHERE key=?", [key], |r| {
            let text = r.get_ref(0)?.as_str()?;
            self.charge(text.len())?;
            Ok(text.to_owned())
        })
        .optional()
    }

    pub fn json(&mut self, db: &Connection, key: &str) -> Result<Value> {
        Ok(self
            .meta(db, key)?
            .and_then(|s| parse(&s).ok())
            .unwrap_or(Value::Null))
    }
}
