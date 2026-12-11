//! Typed column reads that fail as `src/core/store/codec.ts` throws: a column of another storage
//! class than the reader expects is a [`StoreError::Decode`] naming it.

use crate::{Row, Snapshot, StoreError, Stored};

fn decode(snapshot: &Snapshot<'_>, column: &str, reason: &str) -> StoreError {
    StoreError::Decode {
        store: snapshot.store().to_owned(),
        column: column.to_owned(),
        reason: reason.to_owned(),
    }
}

fn stored<'r>(row: &'r Row, column: &str) -> &'r Stored {
    row.get(column).unwrap_or(&Stored::Null)
}

/// `str`: TEXT.
pub(crate) fn text(s: &Snapshot<'_>, row: &Row, column: &str) -> Result<String, StoreError> {
    match stored(row, column) {
        Stored::Text(text) => Ok(text.clone()),
        _ => Err(decode(s, column, "is not text")),
    }
}

/// `strOrNull`: TEXT or NULL.
pub(crate) fn text_or_null(
    s: &Snapshot<'_>,
    row: &Row,
    column: &str,
) -> Result<Option<String>, StoreError> {
    match stored(row, column) {
        Stored::Null => Ok(None),
        _ => text(s, row, column).map(Some),
    }
}

/// `num` on an INTEGER column of a STRICT table: an integer.
pub(crate) fn integer(s: &Snapshot<'_>, row: &Row, column: &str) -> Result<i64, StoreError> {
    match stored(row, column) {
        Stored::Integer(n) => Ok(*n),
        _ => Err(decode(s, column, "is not an integer")),
    }
}

/// `numOrNull` on an INTEGER column.
pub(crate) fn integer_or_null(
    s: &Snapshot<'_>,
    row: &Row,
    column: &str,
) -> Result<Option<i64>, StoreError> {
    match stored(row, column) {
        Stored::Null => Ok(None),
        _ => integer(s, row, column).map(Some),
    }
}
