//! Spec 001 D6 (001-171, here 032-904): a new failure is told at once, and its
//! file runs once more by itself. TS `scheduler/rerun.ts` and
//! `rerun-memory.ts`, with their `meta` row. What is new is judged against the
//! rows before this run replaces them, in the same transaction.
use super::metadata::{Recent, identity, number};
use super::*;
use squeal_json::object;

/// A wider failure is a mass break: rarely chance, and twice the work.
const CAP: usize = 8;
/// The paths a note names.
const NAMED: usize = 5;

/// A file of this run with a new failure that is due to run once more.
pub(super) struct Due {
    file: TestFileRef,
    key: String,
    /// Only the file itself failed, after all its tests had passed. The next
    /// run replaces that error, so `why` keeps it apart.
    after_tests: bool,
}

fn row(wt: &str) -> String {
    format!("reruns:{wt}")
}

/// One entry for each file: the key it was looked at again, and whether that
/// is still to come.
fn memory(tx: &Transaction<'_>, wt: &str) -> Result<Vec<(TestFileRef, String, bool)>> {
    let Some(Value::Array(rows)) = remote::read(tx, &row(wt))? else {
        return Ok(vec![]);
    };
    let entry = |v: &Value| {
        Some((
            TestFileRef::from_json(&v["testFile"])?,
            v["key"].as_str()?.to_owned(),
            v["pending"].as_bool()?,
        ))
    };
    Ok(rows.iter().filter_map(entry).collect())
}

/// The second looks a daemon owed and never had.
pub(crate) fn owed(tx: &Transaction<'_>, wt: &str) -> Result<Vec<(TestFileRef, String)>> {
    let open = memory(tx, wt)?.into_iter().filter(|m| m.2);
    Ok(open.map(|(file, key, _)| (file, key)).collect())
}

/// `failsAfterTestsPassed`: a skipped test, or none, is not that.
fn after_tests(states: &[State]) -> bool {
    let mut tests = (states.iter())
        .filter(|s| s.check != Check::File)
        .peekable();
    tests.peek().is_some() && tests.all(|s| s.outcome == Outcome::Pass)
}

/// Before any replacement. A failure that replaces a peer's confirms it: two
/// runs failed (001-170).
pub(super) fn due(tx: &Transaction<'_>, b: &Captured) -> Result<Vec<Due>> {
    let mut out = vec![];
    let mut before = None;
    for (c, asked) in b.changes.iter().zip(&b.asked) {
        let Some(key) = &c.key else { continue };
        let mut failed = (c.states.iter())
            .filter(|s| s.outcome == Outcome::Fail)
            .peekable();
        let after_tests = after_tests(&c.states);
        if asked.forced || (asked.grouped && !after_tests) || failed.peek().is_none() {
            continue;
        }
        let (memory, stmt) = match &mut before {
            Some(read) => read,
            none => none.insert((
                memory(tx, &b.run.worktree)?,
                tx.prepare(
                    "SELECT c.kind,c.full_name FROM checks c WHERE c.project=? AND c.test_path=?
                     AND c.kind IN ('test','file') AND (
                     EXISTS(SELECT 1 FROM results r WHERE r.check_id=c.id AND r.key=? AND r.outcome='fail')
                     OR EXISTS(SELECT 1 FROM known_states s WHERE s.check_id=c.id
                               AND s.worktree_id=? AND s.outcome='fail'))",
                )?,
            )),
        };
        if memory.iter().any(|(f, k, _)| *f == c.file && k == key) {
            continue;
        }
        let mut old = HashSet::new();
        let mut rows = stmt.query(params![c.file.project, c.file.path, key, b.run.worktree])?;
        while let Some(row) = rows.next()? {
            old.insert(match row.get_ref(0)?.as_str()? {
                "file" => Check::File,
                _ => Check::Test(row.get::<_, String>(1)?.into()),
            });
        }
        if failed.any(|s| !old.contains(&s.check)) {
            out.push(Due {
                file: c.file.clone(),
                key: key.clone(),
                after_tests,
            });
        }
    }
    Ok(out)
}

/// After the replacement. Returns what to run once more. Any result of a file
/// ends the look it was owed: at that key, or because its key moved.
pub(super) fn remember(
    tx: &Transaction<'_>,
    b: &Captured,
    mut due: Vec<Due>,
) -> Result<Vec<(TestFileRef, String)>> {
    let wt = &b.run.worktree;
    if due.len() > CAP {
        let paths: Vec<_> = due.iter().map(|d| d.file.path.as_str()).collect();
        let mut shown = paths[..NAMED].join(", ");
        shown += &format!(" and {} more", paths.len() - NAMED);
        let n = due.len();
        let text = format!(
            "{n} test files failed anew in one tier, more than the {CAP} Squeal re-runs: \
             a mass break is not re-run ({shown})"
        );
        let mut note = squeal_json::Object::new();
        note.insert("at", b.at);
        note.insert("text", text);
        crate::registration::notes::insert(tx, wt, note, Some(b.revision))?;
        due.clear();
    }
    let ran: HashSet<_> = (b.changes.iter())
        .filter(|c| c.key.is_some())
        .map(|c| &c.file)
        .collect();
    let mut entries = memory(tx, wt)?;
    let mut changed = !due.is_empty();
    for (file, _, pending) in &mut entries {
        changed |= *pending && ran.contains(file);
        *pending &= !ran.contains(file);
    }
    if changed {
        entries.retain(|(f, ..)| due.iter().all(|d| d.file != *f));
        entries.extend(due.iter().map(|d| (d.file.clone(), d.key.clone(), true)));
        // A removed file needs no memory.
        let mut listed = tx
            .prepare("SELECT 1 FROM test_file_keys WHERE worktree_id=? AND project=? AND path=?")?;
        let mut rows = vec![];
        for (f, key, pending) in &entries {
            if listed.exists(params![wt, f.project, f.path])? {
                rows.push(object! {"testFile"=>f.json(), "key"=>key, "pending"=>*pending});
            }
        }
        remote::put(tx, &row(wt), Value::Array(rows))?;
    }
    if due.iter().any(|d| d.after_tests) {
        first_errors(tx, b, &due)?;
    }
    Ok(due.into_iter().map(|d| (d.file, d.key)).collect())
}

/// TS `state/rerun-first.ts`. A second failure in its place is no flaky note.
fn first_errors(tx: &Transaction<'_>, b: &Captured, due: &[Due]) -> Result<()> {
    let mut kept = Recent::read(tx, "rerun-first-failures".into(), |v| {
        ["key", "runId", "worktreeId", "failure"]
            .iter()
            .all(|&k| v[k].as_js_str().is_some())
            && number(&v["at"])
    })?;
    for d in due.iter().filter(|d| d.after_tests) {
        let of = |c: &&Change| c.file == d.file;
        let failure = (b.changes.iter().find(of))
            .and_then(|c| c.failures.get(&Check::File))
            .and_then(|f| f.text.summary.as_ref());
        if let Some(failure) = failure {
            let first = object! {"key"=>&d.key, "runId"=>&b.run.run_id,
            "worktreeId"=>&b.run.worktree, "failure"=>failure.clone(), "at"=>b.at};
            kept.set(identity(&d.file, &Check::File), Some(first));
        }
    }
    kept.save(tx)
}
