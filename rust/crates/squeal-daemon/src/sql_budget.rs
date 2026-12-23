//! Charge borrowed SQLite cells before copying them. Hook guards frame rows
//! with R and reals with F. Persisted witnesses have no row marker, R for
//! reals and fixed-width lengths: recovery must still verify older witnesses.
use rusqlite::{Error, Result, Row, types::ValueRef};
use sha2::{Digest, Sha256};

// Closure JSON repeats the same source paths across thousands of tests.
// This larger budget is only for hashing borrowed cells, never for decoding.
pub(crate) const WALK_HASH_BYTES: usize = 64 << 20;

pub(crate) fn hash_text(hash: &mut Sha256, left: &mut usize, text: Option<&str>) -> Result<()> {
    if let Some(text) = text {
        *left = left.checked_sub(text.len()).ok_or(Error::InvalidQuery)?;
        hash.update((text.len() as u64).to_le_bytes());
        hash.update(text);
    } else {
        hash.update(u64::MAX.to_le_bytes());
    }
    Ok(())
}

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
    pub(crate) fn begin_row(&mut self) -> Result<()> {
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
        self.feed(row, |chunk| hash.update(chunk))
    }

    pub(crate) fn remaining(&self) -> usize {
        self.bytes
    }

    pub(crate) fn feed(&mut self, row: &Row<'_>, mut write: impl FnMut(&[u8])) -> Result<()> {
        self.begin_row()?;
        let guard = matches!(self.format, Format::Guard { .. });
        if guard {
            write(b"R");
        }
        for i in 0..row.as_ref().column_count() {
            match row.get_ref(i)? {
                ValueRef::Null => write(b"N"),
                ValueRef::Integer(n) => {
                    write(b"I");
                    write(&n.to_le_bytes());
                }
                ValueRef::Real(n) => {
                    write(if guard { b"F" } else { b"R" });
                    write(&n.to_le_bytes());
                }
                ValueRef::Text(s) => {
                    self.charge(s.len())?;
                    write(b"T");
                    if guard {
                        write(&s.len().to_le_bytes());
                    } else {
                        write(&(s.len() as u64).to_le_bytes());
                    }
                    write(s);
                }
                ValueRef::Blob(_) => return Err(Error::InvalidQuery),
            }
        }
        Ok(())
    }
}
