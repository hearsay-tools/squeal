//! Charge borrowed SQLite cells before copying them. Hash row boundaries,
//! types and lengths as well as payloads for immediate transaction checks.
use crate::sql_budget::SqlBudget;
use rusqlite::{Error, Result, Row, Transaction};
use sha2::{Digest, Sha256};
use squeal_json::{Value, parse};

pub(super) const CHECKS: usize = 16384;
pub(super) const FILES: usize = 2048;

pub(super) struct Budget {
    hash: Sha256,
    budget: SqlBudget,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            hash: Sha256::new(),
            budget: SqlBudget::guard(131_072),
        }
    }
}

impl Budget {
    pub fn finish(self) -> [u8; 32] {
        self.hash.finalize().into()
    }
    pub fn charge(&mut self, n: usize) -> Result<()> {
        self.budget.charge(n)
    }
    pub fn row(&mut self, row: &Row<'_>) -> Result<()> {
        self.budget.row(&mut self.hash, row)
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
