//! 011 C15: a named wait asks one run of a test file at a key, in all worktrees
//! of the clone together. While that request is open, or another worktree runs
//! the file, nobody asks a second one. Once it has given a result it bars none
//! (032-1223): the result can be of a worktree whose failure does not count
//! here (001-170), or one that the daemon cannot take. Only a request that gave
//! no result stays the last one, or each wait would run such a file again.
//! One that ended as `lost` met no machine, and bars none either: the daemon
//! asks the machine again, and runs nothing here for it. One that a machine
//! refused bars the others as before, until that machine is lost (032-1278).
//! While the global setup of its project is broken here, none bars: the file did
//! not run, and no change of a key tells that the setup works again (032-1415).
use super::{ask::Ask, *};
use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use squeal_states::{
    claimant_of,
    states::{Tally, class_of},
};
use squeal_store::{ReadOptions, Snapshot, StoreError, StoreKind, repos::TestFileRef};
use std::{collections::HashMap, io};

/// What a wait may do for a file without a result.
pub(super) enum Turn {
    /// The row has moved since the look. The next one sees how.
    Moved,
    /// A run goes on in another worktree, or one is asked for and has not ended.
    Elsewhere,
    /// The last request at this key gave no result.
    Barred,
    Ask(Validity),
}

fn budget(end: Instant) -> io::Result<Duration> {
    end.checked_duration_since(Instant::now())
        .filter(|d| d.as_millis() > 0)
        .ok_or(io::ErrorKind::TimedOut.into())
}

/// The kept requests and the facts that outlive them.
struct Kept {
    rows: Vec<Value>,
    facts: Vec<Value>,
    away: HashMap<(TestFileRef, String), records::Away>,
    /// The machine of this worktree is not reached now.
    unreachable: bool,
}

impl Kept {
    fn read(db: &Snapshot<'_>, wt: &str) -> Result<Self, StoreError> {
        let read = |name| records::read(db.connection(), name).map_err(|e| db.error(e));
        let rows = read("retries")?;
        Ok(Self {
            away: records::away(&rows),
            rows,
            facts: read("retries-asked")?,
            unreachable: db
                .meta(&format!("remote-summary:{wt}"))?
                .is_some_and(|line| squeal_text::detail::remote::unreachable(&line)),
        })
    }
    fn at<'a>(&'a self, file: &'a TestFileRef, key: &'a str) -> impl Iterator<Item = &'a Value> {
        self.rows.iter().filter(move |r| {
            r["key"] == key
                && r["testFile"]["project"] == file.project.as_str()
                && r["testFile"]["path"] == file.path.as_str()
        })
    }
    /// When a run was last asked for, if that asked the side with the last word.
    fn asked(&self, file: &TestFileRef, key: &str) -> Option<i64> {
        let facts = self
            .facts
            .iter()
            .filter(|r| r[0] == file.project.as_str() && r[1] == file.path.as_str() && r[2] == key);
        let facts = facts.map(|r| r[3].as_i64());
        let rows = self.at(file, key).map(|r| r["askedAt"].as_i64());
        let last = facts.chain(rows).map(|at| at.unwrap_or(i64::MAX)).max();
        let away = self.away.get(&(file.clone(), key.to_owned()));
        last.filter(|_| !away.is_some_and(|a| a.lost || self.unreachable))
    }
}

/// Each file's turn, from one read of the store that holds up no writer, and
/// when that was.
pub(super) fn turns(
    live: &Live,
    store: &Store,
    candidates: &[&selection::File],
    end: Instant,
) -> Result<(Vec<Turn>, i64), Box<dyn std::error::Error>> {
    let stats = live.registrations(&store.id, end)?;
    let options = ReadOptions {
        retry: budget(end)?,
        ..ReadOptions::default()
    };
    let now = crate::status::wall_ms() as i64;
    let turns = squeal_store::read_with(&live.database()?, StoreKind::Main, options, |db| {
        let kept = Kept::read(db, &store.id)?;
        let turn = |f: &&selection::File| turn(db, &store.id, f, &kept, now, &stats);
        candidates.iter().map(turn).collect()
    })?;
    Ok((turns, now))
}

/// What one transaction made of the files that were free at the look.
#[derive(Default)]
pub(super) struct Recorded {
    pub asks: Vec<Ask>,
    /// Another wait was faster at these keys, or the row has moved since the
    /// look: a listing takes its key away for a moment (032-1255). Neither
    /// says anything about a verdict here, so they need another look.
    pub raced: Vec<(TestFileRef, String)>,
    /// One of them for another wait's request, and one for its row alone.
    pub lost: bool,
    pub moved: bool,
}

/// Stores the requests of the files that still may have one, `seen` at the look.
pub(super) fn record(
    live: &Live,
    store: &Store,
    candidates: &[&selection::File],
    seen: i64,
    session: &str,
    end: Instant,
) -> Result<Recorded, Box<dyn std::error::Error>> {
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
    squeal_store::withdrawn::hide(&db, false)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.busy_timeout(Duration::ZERO)?;
    if tx.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? != 1 {
        return Err("not a v1 store".into());
    }
    let snapshot = Snapshot::borrowed(&tx, StoreKind::Main);
    let now = crate::status::wall_ms() as i64;
    let mut kept = Kept::read(&snapshot, &store.id)?;
    let mut done = Recorded::default();
    let mut backfill = false;
    for &candidate in candidates {
        budget(end)?;
        let file = &candidate.row.test_file;
        let Some(key) = candidate.row.key.as_ref() else {
            continue;
        };
        let turn = turn(&snapshot, &store.id, candidate, &kept, now, &stats)?;
        // One that was asked since the look can have ended by now, too.
        let since = kept.asked(file, key).is_some_and(|asked| asked >= seen);
        let state = match turn {
            turn if since || matches!(turn, Turn::Moved | Turn::Elsewhere) => {
                let moved = !since && matches!(turn, Turn::Moved);
                done.moved |= moved;
                done.lost |= !moved;
                done.raced.push((file.clone(), key.clone()));
                continue;
            }
            Turn::Ask(state) => state,
            _ => {
                backfill |= kept.at(file, key).next().is_some();
                continue;
            }
        };
        let id = squeal_ci::parts::uuid()?;
        kept.rows.push(object! {
            "id"=>&id,"testFile"=>file.json(),"key"=>key,"session"=>session,
            "reason"=>"environment","askedAt"=>now,"askedIn"=>&store.id,
            "claim"=>Value::Null,"end"=>Value::Null,"noResult"=>true,"wait"=>true
        });
        done.asks.push(Ask {
            file: file.clone(),
            state: state.as_str(),
            key: key.clone(),
            id,
            outcome: None,
        });
    }
    if backfill || !done.asks.is_empty() {
        records::write(&tx, kept.rows, kept.facts, now)?;
    }
    tx.busy_timeout(budget(end)?)?;
    tx.commit()?;
    Ok(done)
}

// Only re-read the named rows while holding the writer, not the entire inventory.
fn turn(
    db: &Snapshot<'_>,
    wt: &str,
    f: &selection::File,
    kept: &Kept,
    now: i64,
    stats: &Value,
) -> Result<Turn, StoreError> {
    let Some(key) = f.row.key.as_deref() else {
        return Ok(Turn::Moved);
    };
    let file = &f.row.test_file;
    let Some(state) = state(db, wt, f, key).map_err(|e| db.error(e))? else {
        return Ok(Turn::Moved);
    };
    if claimant_of(db, wt, file, key, now)?.is_some()
        || runs_elsewhere(db, wt, file, key, stats).map_err(|e| db.error(e))?
        || kept.at(file, key).any(|r| r["end"].is_null())
    {
        return Ok(Turn::Elsewhere);
    }
    let answered = |asked| answered(db, wt, file, key, asked).map_err(|e| db.error(e));
    Ok(match kept.asked(file, key) {
        Some(asked) if !answered(asked)? => Turn::Barred,
        _ => Turn::Ask(state),
    })
}

/// Whether a run has stored a result at this key since then, or a setup failed.
fn answered(
    db: &Snapshot<'_>,
    wt: &str,
    file: &TestFileRef,
    key: &str,
    asked: i64,
) -> rusqlite::Result<bool> {
    db.connection().query_row(
        "SELECT EXISTS(SELECT 1 FROM checks c JOIN results r ON r.check_id=c.id AND r.key=?3
         WHERE c.project=?1 AND c.test_path=?2 AND c.kind='file' AND r.recorded_at>=?4)
         OR EXISTS(SELECT 1 FROM known_states s JOIN checks c ON c.id=s.check_id
         WHERE s.worktree_id=?5 AND c.project=?1 AND c.kind='setup' AND s.outcome='fail')",
        (&file.project, &file.path, key, asked, wt),
        |r| r.get(0),
    )
}

/// An open worktree of this daemon runs the file at this key.
fn runs_elsewhere(
    db: &Snapshot<'_>,
    wt: &str,
    file: &TestFileRef,
    key: &str,
    stats: &Value,
) -> rusqlite::Result<bool> {
    let mut running = db.connection().prepare(
        "SELECT k.worktree_id FROM main.test_file_keys r
         CROSS JOIN test_file_keys k USING(worktree_id,project,path)
         WHERE r.key=?1 AND k.key=?1 AND k.project=?2 AND k.path=?3
         AND k.worktree_id<>?4 AND k.pending='running'",
    )?;
    let mut others = running.query((key, &file.project, &file.path, wt))?;
    while let Some(row) = others.next()? {
        let id: String = row.get(0)?;
        if list(&stats["roots"])
            .iter()
            .any(|r| r["phase"] == "active" && r["worktree"] == id.as_str())
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Stale or unknown, if the file is still at that key with nothing pending.
fn state(
    db: &Snapshot<'_>,
    wt: &str,
    f: &selection::File,
    key: &str,
) -> rusqlite::Result<Option<Validity>> {
    let conn = db.connection();
    let file = &f.row.test_file;
    let matches: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM test_file_keys WHERE worktree_id=? AND project=?
         AND path=? AND key=? AND pending IS NULL)",
        (wt, &file.project, &file.path, key),
        |r| r.get(0),
    )?;
    if !matches {
        return Ok(None);
    }
    let mut states = conn.prepare(
        "SELECT DISTINCT s.validity FROM checks c JOIN known_states s ON c.id=s.check_id
         WHERE s.worktree_id=? AND c.project=? AND c.test_path=? AND c.kind!='setup'",
    )?;
    let mut rows = states.query((wt, &file.project, &file.path))?;
    let mut tally = Tally::default();
    while let Some(row) = rows.next()? {
        let validity =
            Validity::of(&row.get::<_, String>(0)?).ok_or(rusqlite::Error::InvalidQuery)?;
        tally.validity[validity.index()] += 1;
        tally.count += 1;
    }
    Ok(match class_of(Some(&f.row), Some(&tally)) {
        state @ (Validity::Stale | Validity::Unknown) => Some(state),
        _ => None,
    })
}
