//! Scratch main-store transactions (032-62). Propagate every error to the
//! transaction owner. Only adopt returned cursors after a successful commit.
mod evidence;
mod merge;
pub(crate) mod refined;
mod revision;
mod rows;
mod serving;
pub(crate) mod unanswered;
pub(crate) mod unlooked;

pub use evidence::{Inventory, replace_exact};
pub use revision::{Revision, apply};
pub(crate) use serving::served;
pub use serving::serving;

use rusqlite::{Error, OptionalExtension, Result, Transaction, params};
use squeal_engine::{assembly::ExactInputs, revision::Record};
use squeal_keys::files::worktree_id;
use std::io;

/// The caller has already validated both canonical paths against Scratch.
pub fn register(
    tx: &Transaction<'_>,
    root: &str,
    common_dir: &str,
    is_main: bool,
    at: i64,
) -> Result<String> {
    let id = worktree_id(root);
    let changed = tx.execute(
        "INSERT INTO worktrees (id,root,common_dir,is_main,registered_at) VALUES (?,?,?,?,?)
         ON CONFLICT(id) DO UPDATE SET registered_at=excluded.registered_at
         WHERE root=excluded.root AND common_dir=excluded.common_dir AND is_main=excluded.is_main",
        params![id, root, common_dir, is_main, at],
    )?;
    if changed != 1 {
        return Err(invalid(format!("conflicting registration for {id}")));
    }
    Ok(id)
}

/// A precondition, not a local engine epoch or a revision number alone.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Cursor {
    id: String,
    revision: i64,
    stamp: Option<String>,
}

impl Cursor {
    fn read(tx: &Transaction<'_>, id: &str) -> Result<Self> {
        let (root, revision): (String, i64) = tx.query_row(
            "SELECT root, COALESCE((SELECT max(number) FROM revisions
                                    WHERE worktree_id=worktrees.id),0)
             FROM worktrees WHERE id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if worktree_id(&root) != id || revision < 0 {
            return Err(invalid(format!(
                "invalid ledger {id} at revision {revision}"
            )));
        }
        Ok(Self {
            id: id.into(),
            revision,
            stamp: get(tx, &key(id, "stamp"))?,
        })
    }

    fn check(&self, tx: &Transaction<'_>) -> Result<()> {
        if Self::read(tx, &self.id)? != *self {
            return Err(invalid(format!(
                "stale ledger {} at revision {}",
                self.id, self.revision
            )));
        }
        Ok(())
    }

    fn advance(&self, tx: &Transaction<'_>, revision: i64, head: &str) -> Result<Self> {
        let nonce: String = tx.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
        let stamp = format!("{nonce}:{head}");
        put(tx, &key(&self.id, "stamp"), &stamp)?;
        Ok(Self {
            id: self.id.clone(),
            revision,
            stamp: Some(stamp),
        })
    }

    fn head(&self) -> Option<&str> {
        let (nonce, head) = self.stamp.as_deref()?.split_once(':')?;
        (nonce.len() == 32
            && head.len() == 64
            && nonce
                .bytes()
                .chain(head.bytes())
                .all(|b| b.is_ascii_hexdigit()))
        .then_some(head)
    }
}

pub struct Snapshot {
    pub cursor: Cursor,
    pub revision: i64,
    pub rows: Vec<(Vec<u8>, Record)>,
    pub exact: Option<ExactInputs>,
}

/// Read together with learned inputs and known results in one short snapshot.
pub fn load(tx: &Transaction<'_>, id: &str) -> Result<Snapshot> {
    let cursor = Cursor::read(tx, id)?;
    let rows = rows::load(tx, id)?;
    let exact = get(tx, &key(id, "exact"))?.and_then(|v| evidence::verify(&cursor, &rows, &v));
    Ok(Snapshot {
        revision: cursor.revision,
        cursor,
        rows,
        exact,
    })
}

/// A whole listing of `revision`: the rows that it left count as listed there,
/// as `KEY_REVISION` reads them.
pub(crate) fn listed(tx: &Transaction<'_>, id: &str, revision: i64) -> Result<()> {
    tx.execute(
        "INSERT INTO meta(key,value) VALUES (?,?) ON CONFLICT(key)
         DO UPDATE SET value=excluded.value WHERE value<>excluded.value",
        [key(id, "listed"), revision.to_string()],
    )?;
    Ok(())
}

/// Another one with each write of the rows that `rows` has, and with more.
pub(crate) fn stamp(tx: &Transaction<'_>, id: &str) -> Result<Option<String>> {
    get(tx, &key(id, "stamp"))
}

fn key(id: &str, field: &str) -> String {
    format!("dev.ledger.{id}.{field}")
}

fn get(tx: &Transaction<'_>, key: &str) -> Result<Option<String>> {
    tx.query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0))
        .optional()
}

fn put(tx: &Transaction<'_>, key: &str, value: &str) -> Result<()> {
    tx.execute(
        "INSERT INTO meta(key,value) VALUES (?,?)
         ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        [key, value],
    )?;
    Ok(())
}

fn invalid(why: impl Into<String>) -> Error {
    Error::ToSqlConversionFailure(io::Error::new(io::ErrorKind::InvalidData, why.into()).into())
}
