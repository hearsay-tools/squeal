//! Charge borrowed SQLite cells before copying them. Hook guards frame rows
//! with R and reals with F. Persisted witnesses have no row marker, R for
//! reals and fixed-width lengths: recovery must still verify older witnesses.
use rusqlite::{Error, Result, Row, types::ValueRef};
use sha2::{Digest, Sha256};

pub(crate) struct SqlBudget {
    bytes: usize,
    format: Format,
}

enum Format {
    Guard { rows: usize },
    History,
}

impl SqlBudget {
    pub(crate) fn guard(rows: usize) -> Self {
        Self {
            bytes: 8 << 20,
            format: Format::Guard { rows },
        }
    }

    pub(crate) fn history(bytes: usize) -> Self {
        Self {
            bytes,
            format: Format::History,
        }
    }

    pub(crate) fn charge(&mut self, n: usize) -> Result<()> {
        self.bytes = self.bytes.checked_sub(n).ok_or(Error::InvalidQuery)?;
        Ok(())
    }

    // The fixed cost bounds history row counts, including the metadata row.
    fn begin_row(&mut self) -> Result<()> {
        match &mut self.format {
            Format::Guard { rows } => *rows = rows.checked_sub(1).ok_or(Error::InvalidQuery)?,
            Format::History => self.charge(64)?,
        }
        Ok(())
    }

    pub(crate) fn history_meta(&mut self, row: &Row<'_>) -> Result<String> {
        self.begin_row()?;
        let text = row.get_ref(0)?.as_str()?;
        self.charge(text.len())?;
        Ok(text.to_owned())
    }

    pub(crate) fn row(&mut self, hash: &mut Sha256, row: &Row<'_>) -> Result<()> {
        self.begin_row()?;
        let guard = matches!(self.format, Format::Guard { .. });
        if guard {
            hash.update(b"R");
        }
        for i in 0..row.as_ref().column_count() {
            match row.get_ref(i)? {
                ValueRef::Null => hash.update(b"N"),
                ValueRef::Integer(n) => {
                    hash.update(b"I");
                    hash.update(n.to_le_bytes());
                }
                ValueRef::Real(n) => {
                    hash.update(if guard { b"F" } else { b"R" });
                    hash.update(n.to_le_bytes());
                }
                ValueRef::Text(s) => {
                    self.charge(s.len())?;
                    hash.update(b"T");
                    if guard {
                        hash.update(s.len().to_le_bytes());
                    } else {
                        hash.update((s.len() as u64).to_le_bytes());
                    }
                    hash.update(s);
                }
                ValueRef::Blob(_) => return Err(Error::InvalidQuery),
            }
        }
        Ok(())
    }
}
