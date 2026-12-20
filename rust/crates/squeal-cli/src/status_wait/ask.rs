//! 011 C15: a single decision at the first synchronized listing. A promotion
//! is not a request record. Only the transaction can give us a run to report.
use super::*;
use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use squeal_daemon::socket::Explicit;
use squeal_states::{
    claimant_of,
    states::{Tally, class_of},
};
use squeal_store::{
    Snapshot, StoreError, StoreKind,
    repos::{PendingPhase, TestFileRef, wait_consumer},
};
use std::{collections::HashMap, io};

pub(super) struct Ask {
    pub file: TestFileRef,
    pub state: &'static str,
    pub outcome: Option<String>,
    key: String,
    id: String,
}

#[derive(Default)]
pub(super) struct Wait {
    decided: bool,
    focused: Vec<TestFileRef>,
    pub committed: Vec<Ask>,
}

impl Wait {
    pub fn observe(&mut self, db: &Snapshot<'_>) -> Result<(), StoreError> {
        if self.committed.is_empty() {
            return Ok(());
        }
        let rows = records::read(db.connection(), "retries").map_err(|e| db.error(e))?;
        let by_id = rows
            .iter()
            .map(|r| (s(&r["id"]), r))
            .collect::<HashMap<_, _>>();
        for ask in &mut self.committed {
            if let Some(row) = by_id.get(ask.id.as_str())
                && let Some(end) = row["end"]["outcome"].as_str()
            {
                ask.outcome = Some(end.into());
            }
        }
        Ok(())
    }
    pub fn holds(&self, f: &selection::File) -> bool {
        f.state == Validity::Pending
            || (f.state != Validity::Current
                && (self.focused.contains(&f.row.test_file)
                    || self.committed.iter().any(|a| {
                        a.outcome.is_none()
                            && a.file == f.row.test_file
                            && Some(&a.key) == f.row.key.as_ref()
                    })))
    }
    /// A mutation (or a race lost at the lock) invalidates the first cut.
    pub fn decide(
        &mut self,
        live: &Live,
        store: &Store,
        selected: &Selection,
        focused: bool,
        end: Instant,
        io: &mut Io<'_>,
    ) -> bool {
        if self.decided || Instant::now() >= end {
            return false;
        }
        self.decided = true;
        let mut promote = vec![];
        let mut candidates = vec![];
        for f in &selected.files {
            if !f.named || f.state == Validity::Current {
                continue;
            }
            if f.row.key.is_none() {
                continue;
            }
            // The clone keeps its queue in memory: a stored row shows no queued phase.
            // An own file awaiting its group's moment is asked as before (`Run`).
            let queued = f.row.pending == Some(PendingPhase::Queued)
                || matches!(f.live, Some(phases::Phase::Queued | phases::Phase::Awaits));
            if focused || queued {
                promote.push(f.row.test_file.clone());
            } else if matches!(f.state, Validity::Stale | Validity::Unknown) {
                candidates.push(f);
            }
        }
        let mut reread = false;
        if !candidates.is_empty() {
            let session = wait_consumer(io.env)
                .session
                .or_else(|| (io.env)("PI_SESSION_ID"))
                .unwrap_or_default();
            match record(live, store, &candidates, &session, end) {
                Ok(asks) => {
                    self.committed = asks;
                    reread = true;
                    if !self.committed.is_empty()
                        && let Err(e) = live.explicit(Explicit::Retries, end)
                    {
                        let _ = writeln!(
                            io.stderr,
                            "Run asked: stored, but the daemon did not acknowledge the request: {e}"
                        );
                    }
                }
                Err(e) => {
                    let _ = writeln!(io.stderr, "Run not asked: {e}");
                }
            }
        }
        // The readers a source path selects, as TS promotes them (row 024-01).
        let readers = promote::readers(store, selected).unwrap_or_else(|e| {
            let _ = writeln!(io.stderr, "squeal status: readers not moved up: {e}");
            promote::Readers::default()
        });
        for chunk in promote::chunks(&promote) {
            if Instant::now() >= end {
                break;
            }
            if live.promote(chunk.to_vec(), end).is_ok() {
                if focused {
                    self.focused.extend_from_slice(chunk);
                }
                reread = true;
            }
        }
        // One queue-only move at the observed revision and keys: no run is
        // asked and no group opened for a reader (spec 032 D15).
        if !readers.is_empty() && Instant::now() < end {
            let action = Explicit::MoveUp {
                revision: readers.revision,
                files: readers.promote,
                release: readers.release,
            };
            match live.explicit(action, end) {
                Ok(()) => reread = true,
                Err(e) => {
                    let _ = writeln!(io.stderr, "squeal status: readers not moved up: {e}");
                }
            }
        }
        reread
    }
}

fn budget(end: Instant) -> io::Result<Duration> {
    end.checked_duration_since(Instant::now())
        .filter(|d| d.as_millis() > 0)
        .ok_or(io::ErrorKind::TimedOut.into())
}

fn record(
    live: &Live,
    store: &Store,
    candidates: &[&selection::File],
    session: &str,
    end: Instant,
) -> Result<Vec<Ask>, Box<dyn std::error::Error>> {
    let end = end.min(Instant::now() + Duration::from_secs(10));
    // Native registrations have no v1 heartbeat. Check their running keys
    // under the same lock as the legacy heartbeat-backed claims.
    let stats = live.registrations(&store.id, end)?;
    let mut db = Connection::open_with_flags(
        live.database()?,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    db.busy_timeout(budget(end)?)?;
    db.pragma_update(None, "trusted_schema", false)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.busy_timeout(Duration::ZERO)?;
    if tx.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? != 1 {
        return Err("not a v1 store".into());
    }
    let snapshot = Snapshot::borrowed(&tx, StoreKind::Main);
    let now = crate::status::wall_ms() as i64;
    let mut rows = records::read(&tx, "retries")?;
    let facts = records::read(&tx, "retries-asked")?;
    let mut asks = vec![];
    let mut backfill = false;
    for &candidate in candidates {
        budget(end)?;
        let file = &candidate.row.test_file;
        let Some(key) = candidate.row.key.as_ref() else {
            continue;
        };
        let Some(state) = eligible(&snapshot, &store.id, candidate, key, now, &stats)? else {
            continue;
        };
        if facts.iter().any(|r| {
            r[0] == file.project.as_str() && r[1] == file.path.as_str() && r[2] == key.as_str()
        }) {
            continue;
        }
        if rows.iter().any(|r| {
            r["key"] == key.as_str()
                && r["testFile"]["project"] == file.project.as_str()
                && r["testFile"]["path"] == file.path.as_str()
        }) {
            backfill = true;
            continue;
        }
        let id = squeal_ci::parts::uuid()?;
        rows.push(object! {
            "id"=>&id,"testFile"=>file.json(),"key"=>key,"session"=>session,
            "reason"=>"environment","askedAt"=>now,"askedIn"=>&store.id,
            "claim"=>Value::Null,"end"=>Value::Null,"noResult"=>true
        });
        asks.push(Ask {
            file: file.clone(),
            state: state.as_str(),
            key: key.clone(),
            id,
            outcome: None,
        });
    }
    if backfill || !asks.is_empty() {
        records::write(&tx, rows, facts, now)?;
    }
    tx.busy_timeout(budget(end)?)?;
    tx.commit()?;
    Ok(asks)
}

// Only re-read the named rows while holding the writer, not the entire inventory.
fn eligible(
    db: &Snapshot<'_>,
    wt: &str,
    f: &selection::File,
    key: &str,
    now: i64,
    stats: &Value,
) -> Result<Option<Validity>, Box<dyn std::error::Error>> {
    let conn = db.connection();
    let file = &f.row.test_file;
    let matches: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM test_file_keys WHERE worktree_id=? AND project=?
         AND path=? AND key=? AND pending IS NULL)",
        (wt, &file.project, &file.path, key),
        |r| r.get(0),
    )?;
    if !matches || claimant_of(db, wt, file, key, now)?.is_some() {
        return Ok(None);
    }
    let mut running = conn.prepare(
        "SELECT worktree_id FROM test_file_keys WHERE key=? AND project=? AND path=?
         AND worktree_id<>? AND pending='running'",
    )?;
    let mut others = running.query((key, &file.project, &file.path, wt))?;
    while let Some(row) = others.next()? {
        let id: String = row.get(0)?;
        if list(&stats["roots"])
            .iter()
            .any(|r| r["phase"] == "active" && r["worktree"] == id.as_str())
        {
            return Ok(None);
        }
    }
    let mut states = conn.prepare(
        "SELECT DISTINCT s.validity FROM checks c JOIN known_states s ON c.id=s.check_id
         WHERE s.worktree_id=? AND c.project=? AND c.test_path=? AND c.kind!='setup'",
    )?;
    let mut rows = states.query((wt, &file.project, &file.path))?;
    let mut tally = Tally::default();
    while let Some(row) = rows.next()? {
        let validity = Validity::of(&row.get::<_, String>(0)?).ok_or("invalid known state")?;
        tally.validity[validity.index()] += 1;
        tally.count += 1;
    }
    Ok(match class_of(Some(&f.row), Some(&tally)) {
        state @ (Validity::Stale | Validity::Unknown) => Some(state),
        _ => None,
    })
}
