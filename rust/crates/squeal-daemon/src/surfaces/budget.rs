//! Bound the missing-main Stop reads at the cells we copy. Ordinary delivery
//! and registration keep their existing behavior and use the same queries.
use crate::sql_budget::{CHECKS, SqlBudget};
use rusqlite::{Connection, OptionalExtension, Result, Row};
use sha2::{Digest, Sha256};
use squeal_json::{Value, parse};

pub(super) struct Budget(Option<(SqlBudget, Sha256)>);

impl Budget {
    pub fn stop() -> Self {
        Self(Some((SqlBudget::guard(CHECKS), Sha256::new())))
    }

    pub fn ordinary() -> Self {
        Self(None)
    }

    pub fn bounded(&self) -> bool {
        self.0.is_some()
    }

    pub fn finish(self) -> [u8; 32] {
        let (_, hash) = self.0.expect("Stop budget");
        hash.finalize().into()
    }

    pub fn row(&mut self, row: &Row<'_>) -> Result<()> {
        if let Some((budget, hash)) = &mut self.0 {
            budget.row(hash, row)?;
        }
        Ok(())
    }

    pub fn meta(&mut self, db: &Connection, key: &str) -> Result<Option<String>> {
        let raw = db
            .query_row("SELECT value FROM meta WHERE key=?", [key], |r| {
                let text = r.get_ref(0)?.as_str()?;
                if let Some((budget, _)) = &mut self.0 {
                    budget.charge(text.len())?;
                }
                Ok(text.to_owned())
            })
            .optional()?;
        if let Some((_, hash)) = &mut self.0 {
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
