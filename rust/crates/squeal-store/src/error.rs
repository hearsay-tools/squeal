//! Why a store could not be read. Every message names the store's path.

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug)]
pub enum StoreError {
    /// No file at the store's path.
    Missing { store: PathBuf },
    /// The store's `user_version` is not the one this reader knows ([`crate::SCHEMA_VERSION`]):
    /// a newer store, or an older one only a writer may migrate (spec 032 D8).
    Version { store: PathBuf, found: i64 },
    /// The store stayed locked for the whole retry budget ([`crate::READ_RETRY`]).
    Busy { store: PathBuf, waited: Duration },
    /// A versioned table is missing: the file is not a store of this kind.
    MissingTable { store: PathBuf, table: String },
    /// An encoded column did not decode (spec 032 D5).
    Decode {
        store: PathBuf,
        column: String,
        reason: String,
    },
    /// A JSON column whose text `JSON.parse` refuses (`codec.ts`'s `json`), with the text, so a
    /// caller can word the `SyntaxError` TypeScript throws.
    Json {
        store: PathBuf,
        column: String,
        text: String,
    },
    /// Any other SQLite error.
    Sqlite {
        store: PathBuf,
        source: rusqlite::Error,
    },
}

impl StoreError {
    /// The store the error is about.
    pub fn store(&self) -> &PathBuf {
        match self {
            StoreError::Missing { store }
            | StoreError::Version { store, .. }
            | StoreError::Busy { store, .. }
            | StoreError::MissingTable { store, .. }
            | StoreError::Decode { store, .. }
            | StoreError::Json { store, .. }
            | StoreError::Sqlite { store, .. } => store,
        }
    }
}

impl StoreError {
    /// SQLite's own message for a SQLite failure, as `sqlite3_errmsg` gives it and `node:sqlite`
    /// throws it: a failure's message, or a prepare error's without the SQL and offset rusqlite's
    /// display adds. `None` for any other error, and for a failure rusqlite met without a
    /// connection handle.
    pub fn sqlite_message(&self) -> Option<&str> {
        match self {
            StoreError::Sqlite {
                source:
                    rusqlite::Error::SqliteFailure(_, Some(message))
                    | rusqlite::Error::SqlInputError { msg: message, .. },
                ..
            } => Some(message),
            _ => None,
        }
    }
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Missing { store } => write!(f, "no Squeal store at {}", store.display()),
            StoreError::Version { store, found } => write!(
                f,
                "store {} has schema version {found}; this Squeal reads version {}",
                store.display(),
                crate::SCHEMA_VERSION
            ),
            StoreError::Busy { store, waited } => write!(
                f,
                "store {} busy, waited {} ms: another process holds the store's lock",
                store.display(),
                waited.as_millis()
            ),
            StoreError::MissingTable { store, table } => {
                write!(f, "store {} has no table {table}", store.display())
            }
            StoreError::Decode {
                store,
                column,
                reason,
            } => {
                write!(
                    f,
                    "store {}: {column} does not decode: {reason}",
                    store.display()
                )
            }
            StoreError::Json { store, column, .. } => {
                write!(f, "store {}: {column} is not JSON", store.display())
            }
            StoreError::Sqlite { store, source } => {
                write!(f, "store {} unreadable: {source}", store.display())
            }
        }
    }
}

impl std::error::Error for StoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            StoreError::Sqlite { source, .. } => Some(source),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::ffi;

    use super::*;

    fn sqlite(source: rusqlite::Error) -> StoreError {
        StoreError::Sqlite {
            store: PathBuf::from("/r/store.sqlite"),
            source,
        }
    }

    #[test]
    fn names_sqlites_own_message_without_the_sql() {
        let prepare = sqlite(rusqlite::Error::SqlInputError {
            error: ffi::Error::new(ffi::SQLITE_ERROR),
            msg: "no such column: worktree_id".into(),
            sql: "SELECT id FROM runs WHERE worktree_id = ?1".into(),
            offset: 26,
        });
        assert_eq!(
            prepare.sqlite_message(),
            Some("no such column: worktree_id")
        );
        let failure = sqlite(rusqlite::Error::SqliteFailure(
            ffi::Error::new(ffi::SQLITE_ERROR),
            Some("no such table: runs".into()),
        ));
        assert_eq!(failure.sqlite_message(), Some("no such table: runs"));
        let bare = sqlite(rusqlite::Error::SqliteFailure(
            ffi::Error::new(ffi::SQLITE_NOMEM),
            None,
        ));
        assert_eq!(bare.sqlite_message(), None);
        assert_eq!(
            sqlite(rusqlite::Error::QueryReturnedNoRows).sqlite_message(),
            None
        );
    }
}
