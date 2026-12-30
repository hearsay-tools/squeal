//! Scratch Main only. A replacement always precedes a departure of a key
//! observed absent. Keep the latest replacement per worktree, even on sweep or
//! expiry, and beside it the chain of the last ones: each with the one before
//! it and whose it was (032-895). Replacements of other keys leave an absence
//! standing. One of this key, or a gap in the chain, does not: an older build
//! wrote only the latest, or more than `KEPT` came between. The end that a
//! session's hook tells is an entry too (032-1232).
use super::{Key, slots};
use rusqlite::{Error, OptionalExtension, Result, Transaction};
use squeal_hooks::Generation;
use squeal_json::{Value, array, parse};
use squeal_keys::digest::sha256_hex;

const PREFIX: &str = "dev.consumer-replacement:";
const CHAIN: &str = "dev.consumer-replacements:";
const KEPT: usize = 32;
/// The fourth value of an entry that is no replacement.
const ENDED: &str = "ended";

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
        if key != &self.key || !key.missing(tx)? {
            return Ok(false);
        }
        let (own, chain) = (owner(key), chain(tx, key)?);
        let (since, whole) = since(&chain, latest(tx, key)?.as_ref(), self.last.as_ref());
        let other = |entry: &&Value| entry[2].as_str().is_some_and(|key| key != own);
        Ok(whole && since.iter().all(other))
    }
}

/// What stood when a call began (032-1232). Unlike an `Absence` it also holds
/// for a session that is registered.
#[derive(Clone)]
pub struct Look(Option<Generation>);

impl Key {
    pub fn look(&self, tx: &Transaction<'_>) -> Result<Look> {
        latest(tx, self).map(Look)
    }

    /// Whether the session said since then that it ends. A sweep is no such
    /// word: it takes what a killed process left, and who resumes that session
    /// registers again. Of more than `KEPT` entries only the last ones count.
    pub fn ended_since(&self, tx: &Transaction<'_>, look: &Look) -> Result<bool> {
        let (own, chain) = (owner(self), chain(tx, self)?);
        let (since, _) = since(&chain, latest(tx, self)?.as_ref(), look.0.as_ref());
        let ended = |e: &&Value| e[2].as_str() == Some(&own) && e[3].as_str() == Some(ENDED);
        Ok(since.iter().any(ended))
    }
}

/// The entries after `last`, the newest first, and whether they reach back to
/// it without a gap.
fn since<'a>(
    chain: &'a [Value],
    now: Option<&'a Generation>,
    last: Option<&Generation>,
) -> (Vec<&'a Value>, bool) {
    let last = last.map(|g| g.0.as_str());
    let mut at = now.map(|g| g.0.as_str());
    let mut found = vec![];
    // Newest last. Each step goes at least one entry back.
    for entry in chain.iter().rev() {
        if at == last || entry[0].as_str() != at {
            break;
        }
        found.push(entry);
        at = entry[1].as_str();
    }
    (found, at == last)
}

fn chain(tx: &Transaction<'_>, key: &Key) -> Result<Vec<Value>> {
    let raw = tx
        .query_row(
            "SELECT value FROM meta WHERE key=?",
            [key.meta(CHAIN)],
            |r| r.get::<_, String>(0),
        )
        .optional()?;
    // What does not decode proves nothing: a chain with a gap.
    Ok(match raw.as_deref().map(parse) {
        Some(Ok(Value::Array(entries))) => entries,
        _ => vec![],
    })
}

/// A session id can be long, and only its equality counts.
fn owner(key: &Key) -> String {
    sha256_hex(&[key.slot().as_bytes()])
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
            if !crate::primitives::valid_generation(id) {
                return Err(Error::InvalidQuery);
            }
            Ok(Generation(id.into()))
        },
    )
    .optional()
}

pub(super) fn replaced(tx: &Transaction<'_>, key: &Key, id: &str) -> Result<()> {
    // Do not repair malformed evidence on registration.
    let before = latest(tx, key)?.map_or(Value::Null, |g| g.0.into());
    push(tx, key, id, array![id, before, owner(key)])
}

/// The session ends by its own word, registered or not. A start that is on its
/// way meanwhile would register it for good.
pub(super) fn ended(tx: &Transaction<'_>, key: &Key) -> Result<()> {
    // What cannot be read stays as it is, and the end itself still counts.
    let before = match latest(tx, key) {
        Err(Error::InvalidQuery) => return Ok(()),
        read => read?.map_or(Value::Null, |g| g.0.into()),
    };
    let id: String = tx.query_row("SELECT 'g'||lower(hex(randomblob(16)))", [], |r| r.get(0))?;
    push(tx, key, &id, array![&id, before, owner(key), ENDED])
}

fn push(tx: &Transaction<'_>, key: &Key, id: &str, entry: Value) -> Result<()> {
    let mut chain = chain(tx, key)?;
    chain.push(entry);
    let old = chain.len().saturating_sub(KEPT);
    slots::put(tx, &key.meta(CHAIN), Value::Array(chain.split_off(old)))?;
    slots::put(tx, &key.meta(PREFIX), id.into())
}
