//! Scratch Main only. A replacement always precedes a departure of a key
//! observed absent. Keep just the latest replacement per worktree, even on
//! sweep or expiry. Unrelated replacements on that root invalidate too.
use super::{Key, slots};
use rusqlite::{Error, OptionalExtension, Result, Transaction};
use squeal_hooks::Generation;

const PREFIX: &str = "dev.consumer-replacement:";

/// Comparison evidence only. The trusted observer must use the same validated
/// scratch database and real root throughout, with fence-aware writers only.
/// Older builders can open and end without moving the fence. Exclude them at
/// the scratch marker; neither database rollback nor external edits are safe.
#[derive(Clone, PartialEq, Eq)]
pub struct Absence {
    key: Key,
    last: Option<Generation>,
}

impl Key {
    /// Capture alongside the first observation in a validated Main snapshot.
    /// None means present. A missing fence in a successful read is the initial
    /// state, not a substitute for a missed snapshot or an unopened store.
    pub fn absence(&self, tx: &Transaction<'_>) -> Result<Option<Absence>> {
        if !self.missing(tx)? {
            return Ok(None);
        }
        Ok(Some(Absence {
            key: self.clone(),
            last: latest(tx, self)?,
        }))
    }

    // An indexed existence check, not a decode of every live generation.
    fn missing(&self, tx: &Transaction<'_>) -> Result<bool> {
        tx.query_row(
            "SELECT NOT EXISTS(SELECT 1 FROM consumers
             WHERE worktree_id=? AND session_id=? AND agent_id=?)",
            self.args(),
            |row| row.get(0),
        )
    }
}

impl Absence {
    // Tag 11 only. Reconstruct comparison evidence, never authority to write.
    pub(crate) fn from_wire(key: Key, last: Option<Generation>) -> Self {
        Self { key, last }
    }

    pub(crate) fn wire(&self) -> (&Key, Option<&Generation>) {
        (&self.key, self.last.as_ref())
    }

    /// Require true under lifecycle exclusion in the same immediate job as
    /// `open_at_stop`. Never adopt a raced registration or refresh a stale prior.
    pub fn current(&self, tx: &Transaction<'_>, key: &Key) -> Result<bool> {
        Ok(key == &self.key && key.missing(tx)? && latest(tx, key)? == self.last)
    }
}

fn latest(tx: &Transaction<'_>, key: &Key) -> Result<Option<Generation>> {
    tx.query_row(
        "SELECT value FROM meta WHERE key=?",
        [key.meta(PREFIX)],
        |row| {
            // Canonical JSON string. Check length before copying any stored text.
            let raw = row.get_ref(0)?.as_str()?;
            let id = raw
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .ok_or(Error::InvalidQuery)?;
            if id.len() != 33
                || !id.starts_with('g')
                || !id
                    .bytes()
                    .skip(1)
                    .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
            {
                return Err(Error::InvalidQuery);
            }
            Ok(Generation(id.into()))
        },
    )
    .optional()
}

pub(super) fn replaced(tx: &Transaction<'_>, key: &Key, id: &str) -> Result<()> {
    // Do not repair malformed evidence on registration.
    latest(tx, key)?;
    slots::put(tx, &key.meta(PREFIX), id.into())
}
