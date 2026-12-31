//! 032-1108. A remote host could have run an older tree under today's key.
//! Remove the proof, not the observation: an unchanged failure is not news.
use super::*;
use crate::{
    journal::queue::Request,
    scratch::Scratch,
    writer::{self, Job, Priority, Writer},
};
use squeal_json::parse;
use squeal_remote::daemon_lane::configured_remote;
use squeal_store::StoreKind;

const MARK: &str = "dev.upgrade.032-1108";

/// The detached owner has no session environment. Look at the launching
/// user's pool file only on first open, outside the writer transaction.
pub(crate) fn before_ready(
    scratch: &Scratch,
    writer: &Writer,
    inherited: bool,
    preparing: impl FnOnce(),
) -> io::Result<()> {
    if !scratch.is_live()
        || writer::snapshot(scratch, StoreKind::Main, |tx| {
            tx.prepare("SELECT 1 FROM meta WHERE key=?")?.exists([MARK])
        })?
    {
        return Ok(());
    }
    preparing();
    let common = scratch.common_dir();
    let path = if inherited {
        std::env::var_os(crate::launch::POOLS_PATH).map(std::path::PathBuf::from)
    } else {
        None
    }
    .unwrap_or_else(crate::launch::pools_path);
    let configured = configured_remote(common, path);
    Request::new(Job::new("upgrade", Priority::Ledger, move |tx| {
        apply(tx, configured)
    }))
    .wait(writer)
}

/// A CLI can read the previous snapshot while the owner is still starting,
/// or with only an older daemon. Use the existing unconfirmed-read fence.
pub fn pending_upgrade(
    s: &squeal_store::Snapshot<'_>,
    common: &std::path::Path,
) -> std::result::Result<bool, squeal_store::StoreError> {
    if s.meta(MARK)?.is_some() {
        return Ok(false);
    }
    let db = s.connection();
    let old = db
        .prepare("SELECT 1 FROM runs WHERE substr(id,33,1)='-' UNION ALL SELECT 1 FROM results WHERE substr(run_id,33,1)='-'")
        .and_then(|mut q| q.exists([]))
        .map_err(|e| s.error(e))?;
    Ok(old
        && (configured_remote(common, crate::launch::pools_path())
            || used_remote(db).map_err(|e| s.error(e))?))
}

// Rust registration token followed by the run sequence. The stable bridge
// keeps its UUID. Imports have no such producer either.
fn rust(id: &str) -> bool {
    id.split_once('-').is_some_and(|(token, seq)| {
        crate::primitives::valid_token(token)
            && !seq.is_empty()
            && seq.bytes().all(|b| b.is_ascii_digit())
    })
}

fn used_remote(tx: &rusqlite::Connection) -> Result<bool> {
    if tx
        .prepare("SELECT 1 FROM meta WHERE key GLOB 'remote-machine:*'")?
        .exists([])?
    {
        return Ok(true);
    }
    if let Some(Value::Object(runs)) = remote::read(tx, "failed-run-remotes")?
        && runs.iter().any(|(id, files)| {
            id.as_str().is_some_and(rust)
                && files
                    .as_object()
                    .is_some_and(|o| o.iter().any(|(_, machine)| machine.as_str().is_some()))
        })
    {
        return Ok(true);
    }
    let mut stmt = tx.prepare("SELECT value FROM meta WHERE key GLOB 'dev.results.*'")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        if let Some((_, body)) = row.get_ref(0)?.as_str()?.split_once(':')
            && let Ok(v) = parse(body)
            && v["remote"].as_str().is_some()
            && v["run"].as_str().is_some_and(rust)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

// 032-1188. Collect candidate rowids from the covering run index before
// reading results. The same predicate works without that index, and does
// not rely on runs still existing. Keep the delete and mark in one job.
pub(super) const RESET: &str = "DELETE FROM results WHERE rowid IN (
        SELECT rowid FROM results WHERE substr(run_id,33,1)='-'
        AND length(run_id)>33 AND substr(run_id,1,32) NOT GLOB '*[^a-f0-9]*'
        AND substr(run_id,34) NOT GLOB '*[^0-9]*')
    AND check_id IN (SELECT id FROM checks WHERE kind IN ('file','test'))";

pub(crate) fn apply(tx: &Transaction<'_>, configured: bool) -> Result<()> {
    // Record a negative decision too. Adding the first pool later is not an upgrade.
    if tx.execute(
        "INSERT OR IGNORE INTO meta(key,value) VALUES (?, '1')",
        [MARK],
    )? == 0
        || !(configured || used_remote(tx)?)
    {
        return Ok(());
    }
    // Results by key, including older sets and the actual-machine key of a
    // routed run. runs.test_files.sets alone cannot supply any outcome.
    tx.execute(RESET, [])?;
    let names = tx
        .prepare("SELECT key FROM meta WHERE key GLOB 'dev.results.*'")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>>>()?;
    let mut evidence = history::Evidence::new(tx)?;
    let mut get = tx.prepare("SELECT value FROM meta WHERE key=?")?;
    let mut put = tx.prepare("UPDATE meta SET value=?2 WHERE key=?1")?;
    let mut owe = tx.prepare(
        "UPDATE main.test_file_keys SET key=NULL,pending='queued'
        WHERE worktree_id=? AND project=? AND path=?",
    )?;
    let mut pending = tx.prepare(
        "UPDATE main.known_states SET validity='pending',pending_phase='queued'
        WHERE worktree_id=? AND check_id IN (SELECT id FROM checks
        WHERE project=? AND test_path=? AND kind IN ('test','file'))",
    )?;
    let mut handover = crate::inventory::Handover::default();
    for key in names {
        let Ok(name) = parse(&key["dev.results.".len()..]) else {
            continue;
        };
        let (Some(wt), Some(project), Some(path)) =
            (name[0].as_str(), name[1].as_str(), name[2].as_str())
        else {
            continue;
        };
        let file = TestFileRef::new(project, path);
        let raw: String = get.query_row([&key], |r| r.get(0))?;
        let mut count = 0;
        let verified = evidence.verify_value(wt, &file, &key, Some(&raw), |_| {
            count += 1;
            Ok(())
        })?;
        // A missing run or a rollback can invalidate a Rust witness. Such
        // a key cannot seed the engine but status still reads its rows.
        let valid = verified.is_some();
        let Some(record) =
            verified.or_else(|| raw.split_once(':').and_then(|(_, body)| parse(body).ok()))
        else {
            continue;
        };
        let Some(run) = record["run"].as_str().filter(|id| rust(id)) else {
            continue;
        };
        if record["key"].as_str().is_none() {
            continue;
        }
        handover.file(tx, wt, project, path)?;
        owe.execute([wt, project, path])?;
        pending.execute([wt, project, path])?;
        // Never re-sign corrupt evidence or stable's changes on a rollback.
        if !valid {
            // Keep the cutover marker but no signature that could become
            // valid again if a missing run or its old rows come back.
            put.execute([key.as_str(), "{}"])?;
            continue;
        }
        // Omit rather than null: null would assert a run that could not be saved.
        let body = Value::Object(
            record
                .as_object()
                .unwrap()
                .iter()
                .filter(|(k, _)| *k != "key")
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        );
        history::witness(
            &mut evidence,
            &mut put,
            wt,
            &file,
            run,
            &to_string(&body),
            count,
        )?;
    }
    handover.finish(tx)
}
