//! The legacy meta row lives only in the initialized scratch Main store.
use crate::{consumers, ledger, scratch::Scratch, writer};
use rusqlite::{Error, OptionalExtension, Result, Transaction};
use squeal_keys::{digest::sha256, files::worktree_id};
use squeal_store::{StoreKind, repos::HEARTBEAT_GRACE_INTERVALS};
use std::{io, path::PathBuf, time::Instant};

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Row {
    pub common: String,
    pub main: i64,
    pub registered: i64,
    pub socket: Option<String>,
    pub interval: Option<i64>,
    pub started: Option<i64>,
    pub version: Option<String>,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct State {
    pub row: Option<Row>,
    pub fresh: bool,
    pub beat: Option<i64>,
    pub digest: Option<[u8; 32]>,
}

fn state(tx: &Transaction<'_>, root: &str, id: &str, at: i64) -> Result<(State, Option<String>)> {
    let mut state = State::default();
    let mut statement = tx.prepare(
        "SELECT root = ?1 AND length(CAST(common_dir AS BLOB)) <= 4096
            AND coalesce(length(CAST(daemon_socket AS BLOB)),0) <= 4096
            AND coalesce(length(CAST(daemon_version AS BLOB)),0) <= 4096,
            common_dir, is_main, registered_at, daemon_socket, daemon_heartbeat_interval_ms,
            daemon_started_at, daemon_version, daemon_heartbeat_at
         FROM worktrees WHERE id = ?2",
    )?;
    let mut rows = statement.query((root, id))?;
    if let Some(row) = rows.next()? {
        if !row.get::<_, bool>(0)? {
            return Err(Error::InvalidQuery);
        }
        let record = Row {
            common: row.get(1)?,
            main: row.get(2)?,
            registered: row.get(3)?,
            socket: row.get(4)?,
            interval: row.get(5)?,
            started: row.get(6)?,
            version: row.get(7)?,
        };
        state.beat = row.get(8)?;
        if record.socket.is_some() {
            let age = at
                .checked_sub(state.beat.ok_or(Error::InvalidQuery)?)
                .ok_or(Error::InvalidQuery)?;
            let grace = record
                .interval
                .filter(|n| *n > 0)
                .and_then(|n| n.checked_mul(HEARTBEAT_GRACE_INTERVALS))
                .ok_or(Error::InvalidQuery)?;
            state.fresh = age <= grace;
        }
        state.row = Some(record);
    }
    let raw: Option<String> = tx.query_row(
        "SELECT CASE WHEN length(CAST(value AS BLOB)) <= 4096 THEN value END FROM meta WHERE key=?",
        [format!("daemon-stopped:{id}")],
        |r| r.get(0),
    ).optional()?;
    state.digest = raw.as_ref().map(|s| sha256(&[s.as_bytes()]));
    Ok((state, raw))
}

/// The serving registration time (032-393) comes from the same snapshot,
/// outside `State`: no stop decision, guard or compare reads it.
pub(super) fn read(
    scratch: &Scratch,
    root: &str,
    id: &str,
    at: i64,
) -> io::Result<(State, Option<String>, Option<i64>)> {
    if !consumers::has_store(scratch)? {
        return Ok((State::default(), None, None));
    }
    writer::snapshot(scratch, StoreKind::Main, |tx| {
        let (state, raw) = state(tx, root, id, at)?;
        Ok((state, raw, ledger::served(tx, id)?))
    })
}

/// Move to an authorized scratch Main job. Return only the committed bool;
/// rejection, rollback, timeout and ambiguous replies are errors, never retry.
pub struct LegacyChange {
    pub(super) db: PathBuf,
    pub(super) root: String,
    pub(super) id: String,
    pub(super) prior: State,
    pub(super) shadow: bool,
    pub(super) at: i64,
    pub(super) deadline: Instant,
    pub(super) replacement: Option<String>,
}

impl LegacyChange {
    pub fn job(self) -> writer::Job<bool> {
        writer::Job::new(self.id.clone(), writer::Priority::Edit, move |tx| {
            self.apply(tx)
        })
        .no_observations()
    }
    pub fn apply(&self, tx: &Transaction<'_>) -> Result<bool> {
        if tx.path() != self.db.to_str() || Instant::now() >= self.deadline {
            return Err(Error::InvalidQuery);
        }
        let (now, _) = state(tx, &self.root, &self.id, self.at)?;
        if now.fresh || self.prior != now {
            return Ok(false);
        }
        let key = format!("daemon-stopped:{}", self.id);
        let changed = match &self.replacement {
            Some(raw) => tx.execute("UPDATE meta SET value=? WHERE key=?", (raw, key))?,
            None => tx.execute("DELETE FROM meta WHERE key=?", [key])?,
        };
        Ok(changed == 1)
    }
}

/// Compare scratch Main facts in a dependent writer job. This cannot check
/// filesystem marks or ownership: pair it with History::recheck outside SQL.
pub struct MainGuard {
    pub(super) db: PathBuf,
    pub(super) root: String,
    pub(super) at: i64,
    pub(super) prior: State,
}

impl MainGuard {
    pub fn revalidate(&self, tx: &Transaction<'_>) -> Result<bool> {
        if tx.path() != self.db.to_str() {
            return Err(Error::InvalidQuery);
        }
        let (now, _) = state(tx, &self.root, &worktree_id(&self.root), self.at)?;
        Ok(now == self.prior)
    }
}

/// 032-1219: the mark that a daemon was stopped is no key or state.
#[cfg(test)]
#[test]
fn the_mark_of_a_stopped_daemon_leaves_the_proof_of_a_worktree() {
    use crate::{
        journal::queue::Request,
        writer::{Writers, proven},
    };
    use std::{fs, os::unix::fs::PermissionsExt, time::Duration};
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    crate::common::git(&dir, &["init", "-q"]);
    let scratch = Scratch::initialize(&dir).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let writer = writers.writer(StoreKind::Main);
    let old = writer::Job::new("w", writer::Priority::Edit, |tx| {
        tx.execute("INSERT INTO meta VALUES('daemon-stopped:w','old')", [])
    });
    Request::new(old).wait(&writer).unwrap();
    proven::listed(&writer, "other");
    for replacement in [Some("new".to_owned()), None] {
        let (prior, ..) = read(&scratch, "/w", "w", 1).unwrap();
        let change = LegacyChange {
            db: scratch.database(StoreKind::Main).unwrap(),
            root: "/w".into(),
            id: "w".into(),
            prior,
            shadow: false,
            at: 1,
            deadline: Instant::now() + Duration::from_secs(5),
            replacement,
        };
        assert!(Request::new(change.job()).wait(&writer).unwrap());
        assert!(proven::holds(&writer, "other"));
    }
}
