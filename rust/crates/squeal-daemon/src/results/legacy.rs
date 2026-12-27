//! One-time bridge from the TS state sink to the ordinary Rust witness reader.
use super::*;
use crate::{
    journal::queue::Request,
    writer::{Job, Priority, Writer},
};
use rusqlite::{Connection, OptionalExtension, Row, Statement};
use squeal_json::{MAX_SAFE_INTEGER, array, object, parse};
use squeal_keys::digest::sha256_text;
use std::collections::HashSet;

// Both sides are unique by check id within this scope. Keep the union, not
// just the intersection: a missing sibling on either side rejects the file.
// A TS inherited observation is dated locally, not at the producer revision.
const CHECKS: &str = "SELECT c.id,c.kind,c.full_name,r.run_id,r.worktree_id,r.revision,r.commit_sha,
    r.dirty,r.recorded_at,r.failure_id,f.summary,f.errors,s.fingerprint,
    s.location_path,s.location_line,s.location_column,
    (s.location_path IS r.location_path AND s.location_line IS r.location_line
        AND s.location_column IS r.location_column) AS same_location,
    (s.check_id=r.check_id AND s.validity='current' AND s.pending_phase IS NULL
        AND s.outcome=r.outcome AND s.duration_ms=r.duration_ms AND r.duration_ms>=0
        AND s.fingerprint IS r.fingerprint AND s.summary IS f.summary AND s.commit_sha IS r.commit_sha
        AND r.dirty IN (0,1) AND r.run_id<>'' AND r.worktree_id<>''
        AND r.revision BETWEEN 0 AND ?5 AND r.recorded_at BETWEEN 0 AND ?5 AND c.id BETWEEN 1 AND ?5
        AND (c.kind='test' OR c.full_name='')
        AND ((r.outcome IN ('pass','skip') AND r.failure_id IS NULL AND r.fingerprint IS NULL)
            OR (r.outcome='fail' AND f.id IS NOT NULL AND f.summary IS NOT NULL AND r.fingerprint IS NOT NULL))
        AND ((r.worktree_id=?1 AND s.origin_kind='own' AND s.observed_at=r.revision
                AND s.origin_worktree IS NULL AND s.origin_commit IS NULL)
            OR (r.worktree_id<>?1 AND r.worktree_id NOT GLOB 'import:*' AND s.origin_kind='inherited'
                AND s.observed_at>=0 AND s.origin_worktree=r.worktree_id AND s.origin_commit IS r.commit_sha))
        AND ((r.location_path IS NULL AND r.location_line IS NULL AND r.location_column IS NULL)
            OR (r.location_path IS NOT NULL AND r.location_line IS NOT NULL AND r.location_column IS NOT NULL))
    ) IS TRUE AS matches_state
    FROM checks c LEFT JOIN known_states s ON s.worktree_id=?1 AND s.check_id=c.id
    LEFT JOIN results r ON r.check_id=c.id AND r.key=?4
    LEFT JOIN failure_texts f ON f.id=r.failure_id
    WHERE c.project=?2 AND c.test_path=?3 AND c.kind IN ('test','file')
        AND (s.check_id IS NOT NULL OR r.check_id IS NOT NULL) ORDER BY c.kind,c.full_name";

// stateFromResult projects the first failure location over the declaration.
// Check the frozen failure id against the actual stored errors, not a reprint.
fn failure_matches(row: &Row<'_>, failure: &str) -> Result<bool> {
    // An equality comparison alone does not ensure the TEXT decodes on load.
    row.get_ref("fingerprint")?.as_str()?;
    let summary: String = row.get("summary")?;
    let errors: String = row.get("errors")?;
    if sha256_text(&to_string(&array![summary, &errors])) != failure {
        return Ok(false);
    }
    let Ok(Value::Array(errors)) = parse(&errors) else {
        return Ok(false);
    };
    let Some(loc) = errors
        .first()
        .and_then(|e| e.get("location"))
        .filter(|v| !v.is_null())
    else {
        return row.get("same_location");
    };
    let (Some(path), Some(line), Some(column)) = (
        loc["path"].as_str(),
        loc["line"].as_i64(),
        loc["column"].as_i64(),
    ) else {
        return Ok(false);
    };
    Ok(
        row.get::<_, Option<String>>("location_path")?.as_deref() == Some(path)
            && row.get::<_, Option<i64>>("location_line")? == Some(line)
            && row.get::<_, Option<i64>>("location_column")? == Some(column),
    )
}

/// TEMPORARY (032-1037): wall and thread CPU of the parts of all steps.
#[derive(Default)]
struct Spent {
    parts: Vec<(&'static str, u64, u64)>,
}
static SPENT: std::sync::Mutex<Spent> = std::sync::Mutex::new(Spent { parts: vec![] });
fn spent<T>(part: &'static str, op: impl FnOnce() -> T) -> T {
    let cpu = || crate::scratch::clock(libc::CLOCK_THREAD_CPUTIME_ID);
    let (wall, before) = (std::time::Instant::now(), cpu());
    let value = op();
    let (wall, cpu) = (wall.elapsed().as_nanos() as u64, cpu() - before);
    let parts = &mut SPENT.lock().unwrap().parts;
    match parts.iter_mut().find(|p| p.0 == part) {
        Some(p) => {
            p.1 += wall;
            p.2 += cpu;
        }
        None => parts.push((part, wall, cpu)),
    }
    value
}
pub(crate) fn spent_line() -> String {
    let parts = std::mem::take(&mut SPENT.lock().unwrap().parts);
    let parts = parts
        .iter()
        .map(|(n, w, c)| format!("{n} {:.0} ms cpu {:.0}", *w as f64 / 1e6, *c as f64 / 1e6));
    format!("TRACE copy: {}", parts.collect::<Vec<_>>().join("; "))
}

struct Selection {
    producer: String,
    revision: i64,
    start: i64,
    end: i64,
    files: HashSet<TestFileRef>,
}

fn selection(row: &Row<'_>) -> Result<Option<Selection>> {
    let Ok(Value::Array(items)) = parse(row.get_ref("test_files")?.as_str()?) else {
        return Ok(None);
    };
    let Some(files) = items
        .iter()
        .map(TestFileRef::from_json)
        .collect::<Option<HashSet<_>>>()
    else {
        return Ok(None);
    };
    Ok((files.len() == items.len()).then_some(Selection {
        producer: row.get("worktree_id")?,
        revision: row.get("revision")?,
        start: row.get("started_at")?,
        end: row.get("ended_at")?,
        files,
    }))
}

struct Verified {
    run: Provenance,
    at: i64,
    order: Vec<i64>,
}

struct Bridge<'a> {
    checks: Statement<'a>,
    runs: Statement<'a>,
    // Many files can belong to one tier. Decode its selection only once.
    selections: HashMap<String, Option<Selection>>,
    failures: metadata::Failures,
}

impl Bridge<'_> {
    fn verify(&mut self, wt: &str, file: &TestFileRef, key: &str) -> Result<Option<Verified>> {
        let mut rows =
            self.checks
                .query(params![wt, file.project, file.path, key, MAX_SAFE_INTEGER])?;
        let mut source = None;
        let mut order = vec![];
        let mut has_file = false;
        while let Some(row) = spent("rows of checks", || rows.next())? {
            if !row.get::<_, bool>("matches_state")? {
                return Ok(None);
            }
            let run = Provenance {
                worktree: row.get("worktree_id")?,
                run_id: row.get("run_id")?,
                revision: row.get("revision")?,
                commit: row.get("commit_sha")?,
                dirty: row.get("dirty")?,
            };
            let at: i64 = row.get("recorded_at")?;
            if source
                .as_ref()
                .is_some_and(|(p, time)| p != &run || *time != at)
            {
                return Ok(None);
            }
            let is_file = row.get_ref("kind")?.as_str()? == "file";
            has_file |= is_file;
            let name = row.get_ref("full_name")?.as_str()?;
            row.get_ref("location_path")?.as_str_or_null()?;
            if let Some(id) = row.get::<_, Option<String>>("failure_id")? {
                let check = if is_file {
                    Check::File
                } else {
                    Check::Test(name.into())
                };
                if !failure_matches(row, &id)?
                    || !self.failures.agrees(file, &check, key, &run.run_id, at)
                {
                    return Ok(None);
                }
            } else if !row.get::<_, bool>("same_location")? {
                return Ok(None);
            }
            source = Some((run, at));
            order.push(row.get::<_, i64>("id")?);
        }
        drop(rows);
        let Some((run, at)) = source.filter(|_| has_file) else {
            return Ok(None);
        };
        if !self.selected(&run, at, file)? {
            return Ok(None);
        }
        Ok(Some(Verified { run, at, order }))
    }

    fn selected(&mut self, run: &Provenance, at: i64, file: &TestFileRef) -> Result<bool> {
        if !self.selections.contains_key(&run.run_id) {
            let selected = spent("selection", || {
                self.runs.query_row([&run.run_id], selection).optional()
            })?
            .flatten();
            self.selections.insert(run.run_id.clone(), selected);
        }
        Ok(self.selections[&run.run_id].as_ref().is_some_and(|s| {
            s.producer == run.worktree
                && s.revision == run.revision
                && (s.start..=s.end).contains(&at)
                && s.files.contains(file)
        }))
    }
}

/// So many files share one job. The jobs of hooks run between two of them.
const STEP: usize = 8;

fn note(wt: &str) -> String {
    format!("dev.ledger.{wt}.copying")
}

/// Whether the proofs of the stable release still have to be copied, and how
/// many files the copy has looked at. TS leaves Rust meta alone on rollback.
/// Neither a damaged stamp nor a single orphan witness permits reconstructing
/// missing evidence from the shared results table. Only a note that this
/// version left, with no engine since, says that a copy goes on.
pub fn legacy_copied(db: &Connection, wt: &str) -> Result<Option<i64>> {
    let has = |key: String| -> Result<bool> {
        db.prepare("SELECT 1 FROM meta WHERE key=?")?.exists([key])
    };
    // An engine starts only after the copy, so another version wrote it.
    if has(format!("dev.ledger.{wt}.stamp"))? {
        return Ok(None);
    }
    let noted = "SELECT CAST(value AS INTEGER) FROM meta WHERE key=?";
    let noted = db.query_row(noted, [note(wt)], |r| r.get(0)).optional()?;
    if noted.is_some() {
        return Ok(noted);
    }
    let owed = !db
        .prepare("SELECT 1 FROM meta WHERE key>=? AND key<?")?
        .exists(history::witness_range(wt))?
        && db
            .prepare("SELECT 1 FROM test_file_keys WHERE worktree_id=? AND key<>'' LIMIT 1")?
            .exists([wt])?;
    Ok(owed.then_some(0))
}

/// In the registration's job, before the engine exists: leaves the note if
/// there is something to copy.
pub(crate) fn owe_legacy(tx: &Transaction<'_>, wt: &str) -> Result<bool> {
    let owed = legacy_copied(tx, wt)?.is_some();
    let change = if owed {
        "INSERT OR IGNORE INTO meta(key,value) VALUES (?,'0')"
    } else {
        "DELETE FROM meta WHERE key=?"
    };
    tx.execute(change, [note(wt)])?;
    Ok(owed)
}

/// Copies what the registration owes, a few files in each job (032-714). In
/// one job it held the store for up to 12 s. The caller has no engine yet: no
/// plan or run of this worktree ever sees a part of the copy.
pub(crate) fn copy_legacy(writer: &Writer, wt: &str) -> io::Result<()> {
    let mut after = Some(TestFileRef::new("", ""));
    while let Some(last) = after {
        let id = wt.to_owned();
        after = Request::new(Job::new(wt, Priority::Ledger, move |tx| {
            spent("step", || step(tx, &id, &last))
        }))
        .wait(writer)?;
    }
    Ok(())
}

/// The files behind `after`, each against the rows as they are now. Returns
/// the last one, or `None` when the copy is complete and its note is gone.
fn step(tx: &Transaction<'_>, wt: &str, after: &TestFileRef) -> Result<Option<TestFileRef>> {
    let mut files = tx.prepare(
        "SELECT project,path,key FROM test_file_keys
         WHERE worktree_id=?1 AND (project,path)>(?2,?3) AND key<>'' AND pending IS NULL
         ORDER BY project,path LIMIT ?4",
    )?;
    let mut rows = files.query(params![wt, after.project, after.path, STEP as i64])?;
    let mut bridge = Bridge {
        checks: tx.prepare(CHECKS)?,
        runs: tx.prepare(
            "SELECT worktree_id,revision,test_files,started_at,ended_at FROM runs
             WHERE id=? AND ended_at IS NOT NULL AND end_state IN ('completed','timed-out','crashed')",
        )?,
        selections: HashMap::new(),
        failures: spent("failures", || metadata::Failures::read(tx, wt))?,
    };
    let remotes =
        spent("remotes", || remote::read(tx, "failed-run-remotes"))?.unwrap_or(Value::Null);
    let mut evidence = history::Evidence::new(tx)?;
    let mut proven = tx.prepare("SELECT 1 FROM meta WHERE key=?")?;
    let mut put = tx.prepare("INSERT INTO meta(key,value) VALUES (?,?)")?;
    let (mut last, mut seen) = (None, 0);
    while let Some(row) = rows.next()? {
        let file = TestFileRef::new(row.get_ref(0)?.as_str()?, row.get_ref(1)?.as_str()?);
        seen += 1;
        last = Some(file.clone());
        // A proof is of this copy or newer. Leave it alone, even a bad one.
        if proven.exists([history::name(wt, &file)])? {
            continue;
        }
        let Ok(key) = row.get_ref(2)?.as_str() else {
            continue;
        };
        let Verified { run, at, order } = match bridge.verify(wt, &file, key) {
            Ok(Some(verified)) => verified,
            // Corrupt TEXT belongs to this file. SQLite errors still abort the job.
            Ok(None) | Err(rusqlite::Error::FromSqlConversionFailure(..)) => continue,
            Err(e) => return Err(e),
        };
        let remote = remotes[run.run_id.as_str()][file.id().as_str()].as_str();
        let body = to_string(&object! {
            "run" => &run.run_id, "revision" => run.revision, "commit" => run.commit.as_ref(),
            "dirty" => run.dirty, "at" => at, "key" => key, "remote" => remote,
            "order" => &order, "producer" => &run.worktree,
        });
        spent("run digest", || evidence.run_sum(&run.run_id))?;
        spent("witness", || {
            history::witness(
                &mut evidence,
                &mut put,
                wt,
                &file,
                &run.run_id,
                &body,
                order.len(),
            )
        })?;
    }
    if seen < STEP {
        tx.execute("DELETE FROM meta WHERE key=?", [note(wt)])?;
        return Ok(None);
    }
    // `squeal start` waits as long as this moves.
    tx.execute(
        "UPDATE meta SET value=CAST(value AS INTEGER)+? WHERE key=?",
        params![STEP as i64, note(wt)],
    )?;
    Ok(last)
}
