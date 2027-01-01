mod partial;
use super::*;
use crate::inventory::Handover;
use dormant::Proven;
pub(crate) use partial::reclassify_partial;
use rusqlite::{Error, OptionalExtension, Statement};
use squeal_json::{object, parse};
use squeal_store::withdrawn;
use std::fmt::Write;

const SCOPE: &str = "worktree_id=?1 AND check_id IN (SELECT id FROM checks WHERE project=?2 AND test_path=?3 AND kind IN ('test','file'))";

/// Keep the root and project updates distinct: peer invalidation must use
/// the (worktree_id, project) index prefix, even for a very large clone.
/// Withdraw the key but keep real demand as `queued` at the same revision,
/// as stable's predecessor rows (011-491, 032-404). NULL is never a claim.
/// An idle or malformed row gets no demand; kept intent is no change.
const KEYS: &str = "UPDATE main.test_file_keys SET key=NULL,
                    pending=CASE WHEN pending IN ('queued','running') THEN 'queued' END
                    WHERE worktree_id=?1 AND (key IS NOT NULL OR pending<>'queued')";

const WITHDRAW: &str =
    "UPDATE main.known_states SET validity=CASE WHEN outcome='unknown' THEN ?3 ELSE ?2 END,
    pending_phase=NULL WHERE worktree_id=?1
    AND (validity IN ('current','pending') OR pending_phase IS NOT NULL)
    AND EXISTS (SELECT 1 FROM checks WHERE id=known_states.check_id AND kind IN ('test','file')
                AND (?4 IS NULL OR project=?4))";

fn withdraw(states: &mut Statement<'_>, worktree: &str, project: Option<&str>) -> Result<()> {
    let (stale, _) = classify(Outcome::Pass, None, None, None);
    let (unknown, _) = classify(Outcome::Unknown, None, None, None);
    states.execute(params![worktree, stale, unknown, project])?;
    Ok(())
}

pub(crate) struct Invalidation<'a> {
    tx: &'a Transaction<'a>,
    handover: Handover<'a>,
    keys: Statement<'a>,
    states: Statement<'a>,
}

impl<'a> Invalidation<'a> {
    pub(crate) fn new(tx: &'a Transaction<'_>) -> Result<Self> {
        Ok(Self {
            tx,
            handover: Handover::default(),
            keys: tx.prepare(&format!("{KEYS} AND project=?2"))?,
            states: tx.prepare(WITHDRAW)?,
        })
    }

    pub(crate) fn project(&mut self, worktree: &str, project: &str) -> Result<bool> {
        self.handover.project(self.tx, worktree, project)?;
        if self.keys.execute([worktree, project])? == 0 {
            return Ok(false);
        }
        withdraw(&mut self.states, worktree, Some(project))?;
        Ok(true)
    }

    pub(crate) fn finish(self) -> Result<()> {
        self.handover.finish(self.tx)
    }

    pub(crate) fn files(
        &mut self,
        worktree: &str,
        project: &str,
        paths: &BTreeSet<&str>,
    ) -> Result<bool> {
        let files = paths.iter().map(|path| TestFileRef::new(project, *path));
        drop_files(
            self.tx,
            worktree,
            &files.collect::<Vec<_>>(),
            &mut self.handover,
        )
    }
}

/// Withdraw claims, not membership or history. Even a late result must
/// classify against NULL until inventory can prove the key again. A whole
/// worktree loses them by one row, and `settle` puts that into its rows.
pub(crate) fn invalidate(
    tx: &Transaction<'_>,
    worktree: &str,
    project: Option<&str>,
) -> Result<bool> {
    if let Some(project) = project {
        let mut batch = Invalidation::new(tx)?;
        let changed = batch.project(worktree, project)?;
        batch.finish()?;
        return Ok(changed);
    }
    withdrawn::withdraw(tx, worktree)
}

/// Before a write that lifts only some files, and before another version may
/// read the store: it knows only the rows (032-1256).
pub fn settle(tx: &Transaction<'_>, worktree: &str) -> Result<bool> {
    if !withdrawn::end(tx, worktree)? {
        return Ok(false);
    }
    let mut handover = Handover::default();
    handover.all(tx, worktree)?;
    let changed = tx.execute(KEYS, [worktree])?;
    handover.finish(tx)?;
    withdraw(&mut tx.prepare(WITHDRAW)?, worktree, None)?;
    Ok(changed > 0)
}

pub(crate) fn invalidate_files(
    tx: &Transaction<'_>,
    wt: &str,
    files: &[TestFileRef],
) -> Result<bool> {
    let mut handover = Handover::default();
    let changed = drop_files(tx, wt, files, &mut handover)?;
    handover.finish(tx)?;
    Ok(changed)
}

fn drop_files<'a>(
    tx: &'a Transaction<'_>,
    wt: &str,
    files: &[TestFileRef],
    handover: &mut Handover<'a>,
) -> Result<bool> {
    let mut keys = tx.prepare(&format!("{KEYS} AND project=?2 AND path=?3"))?;
    let mut states = tx.prepare(&format!("UPDATE main.known_states SET validity=CASE WHEN outcome='unknown' THEN ?5 ELSE ?4 END, pending_phase=NULL WHERE {SCOPE} AND (validity IN ('current','pending') OR pending_phase IS NOT NULL)"))?;
    let (stale, _) = classify(Outcome::Pass, None, None, None);
    let (unknown, _) = classify(Outcome::Unknown, None, None, None);
    let mut changed = false;
    for f in files {
        handover.file(tx, wt, &f.project, &f.path)?;
        changed |= keys.execute([wt, &f.project, &f.path])? > 0;
        states.execute(params![wt, f.project, f.path, stale, unknown])?;
    }
    Ok(changed)
}

/// After replacing test_file_keys, before committing that same transaction.
/// No result lookup: shared rows can have the same timestamp and owner-independent key.
pub fn reclassify(tx: &Transaction<'_>, worktree: &str, delisted: &[TestFileRef]) -> Result<()> {
    reclassify_beside(tx, worktree, delisted, Files::All, &Proven::new())
}

pub(crate) fn reclassify_files(
    tx: &Transaction<'_>,
    worktree: &str,
    delisted: &[TestFileRef],
    changed: &[TestFileRef],
) -> Result<()> {
    let files = Files::Changed(changed);
    reclassify_beside(tx, worktree, delisted, files, &Proven::new())
}

pub(crate) enum Files<'a> {
    All,
    Changed(&'a [TestFileRef]),
    Keyed,
}

/// After a take-over in this transaction. The files that it proved stand as
/// they are, so nobody looks at them a second time (032-1390).
pub(crate) fn reclassify_beside(
    tx: &Transaction<'_>,
    worktree: &str,
    delisted: &[TestFileRef],
    files: Files<'_>,
    proven: &Proven,
) -> Result<()> {
    let mut forget = tx.prepare("DELETE FROM meta WHERE key=?")?;
    let mut remove = tx.prepare(&format!("DELETE FROM main.known_states WHERE {SCOPE}"))?;
    for f in delisted {
        remove.execute(params![worktree, f.project, f.path])?;
        forget.execute([history::name(worktree, f)])?;
    }
    if tx
        .prepare("SELECT 1 FROM known_states WHERE worktree_id=?")?
        .exists([worktree])?
    {
        classify_files(tx, worktree, files, proven)?;
    }
    runners(tx, worktree)
}

/// How many files the saves of each worktree looked at.
#[cfg(feature = "dev-harness")]
static CLASSIFIED: std::sync::Mutex<std::collections::BTreeMap<String, usize>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

#[cfg(feature = "dev-harness")]
pub fn classified(worktree: &str) -> usize {
    (CLASSIFIED.lock().unwrap().get(worktree)).map_or(0, |n| *n)
}

fn classify_files(
    tx: &Transaction<'_>,
    worktree: &str,
    files: Files<'_>,
    proven: &Proven,
) -> Result<()> {
    let mut evidence = history::Evidence::new(tx)?;
    let mut cache = crate::inventory::witness::Batch::new();
    // Encode SQLite integers directly. JS number formatting rounds IDs above 2^53.
    let mut current = String::from("[");
    let matched = "CASE WHEN outcome='unknown' THEN 'unknown' ELSE 'current' END";
    let mut restore = tx.prepare(&format!(
        "UPDATE main.known_states SET validity={matched},pending_phase=NULL
         WHERE worktree_id=? AND check_id IN (SELECT value FROM json_each(?))
         AND (validity<>{matched} OR pending_phase IS NOT NULL)"
    ))?;
    let mut flush = |ids: &mut String| -> Result<()> {
        ids.push(']');
        restore.execute([worktree, ids.as_str()])?;
        ids.truncate(1);
        Ok(())
    };
    let validity = "CASE WHEN outcome='unknown' THEN ?5 ELSE ?4 END";
    let mut update = tx.prepare(&format!(
        "UPDATE main.known_states SET validity={validity},pending_phase=?6
         WHERE {SCOPE} AND (validity IS NOT {validity} OR pending_phase IS NOT ?6)"
    ))?;
    let mut visit = |row: &rusqlite::Row<'_>| -> Result<()> {
        #[cfg(feature = "dev-harness")]
        {
            let mut all = CLASSIFIED.lock().unwrap();
            *all.entry(worktree.into()).or_default() += 1;
        }
        let file = TestFileRef {
            project: row.get(0)?,
            path: row.get(1)?,
        };
        if proven.contains(&file) {
            cache.carry(history::name(worktree, &file));
            return Ok(());
        }
        let key: Option<String> = row.get(2)?;
        let pending: Option<String> = row.get(3)?;
        // Take IDs from the actual witnessed rows, not from metadata. Never
        // promote any of them unless the *whole* file and its run verify.
        let start = current.len();
        let prior = evidence.verified(worktree, &file, &mut cache, |id| {
            if current.len() > 1 {
                current.push(',');
            }
            write!(current, "{id}").expect("writing to String");
        })?;
        let (validity, phase) = classify(
            Outcome::Pass,
            prior.as_deref(),
            key.as_deref(),
            pending.as_deref(),
        );
        // A revision withdraws even unchanged keys. Restore matching files in
        // one indexed pass rather than resolving all their checks a second time.
        if validity == "current" && pending.is_none() {
            if current.len() >= 64 * 1024 {
                flush(&mut current)?;
            }
            return Ok(());
        }
        current.truncate(start);
        let (unknown, _) = classify(Outcome::Unknown, None, key.as_deref(), pending.as_deref());
        update.execute(params![
            worktree,
            file.project,
            file.path,
            validity,
            unknown,
            phase
        ])?;
        Ok(())
    };
    if let Files::Changed(changed) = files {
        let mut stmt = tx.prepare("SELECT project,path,key,pending FROM test_file_keys WHERE worktree_id=? AND project=? AND path=?")?;
        for f in changed {
            stmt.query_row([worktree, &f.project, &f.path], &mut visit)?;
        }
    } else {
        let sql = if matches!(files, Files::Keyed) {
            "SELECT project,path,key,pending FROM test_file_keys
             WHERE worktree_id=? AND key IS NOT NULL ORDER BY project,path"
        } else {
            history::FILES
        };
        let mut stmt = tx.prepare(sql)?;
        let mut files = stmt.query([worktree])?;
        while let Some(row) = files.next()? {
            visit(row)?;
        }
    }
    if current.len() > 1 {
        flush(&mut current)?;
    }
    cache.finish();
    Ok(())
}

// scheduler/ledger.ts records the current project's runner, not a launch
// attribution. Keep retired projects, and never guess from a file extension.
fn runners(tx: &Transaction<'_>, wt: &str) -> Result<()> {
    let key = format!("runners:{wt}");
    let old: Option<String> = tx
        .query_row("SELECT value FROM meta WHERE key=?", [&key], |r| r.get(0))
        .optional()?;
    let mut entries = match old.as_deref().and_then(|s| parse(s).ok()) {
        Some(Value::Array(rows)) => rows,
        _ => vec![],
    };
    let mut stmt = tx.prepare(
        "SELECT h.project,e.descriptor FROM worktree_environment_hashes h
        JOIN environments e ON e.hash=h.hash WHERE h.worktree_id=?1 AND EXISTS
        (SELECT 1 FROM test_file_keys k WHERE k.worktree_id=?1 AND k.project=h.project)
        ORDER BY h.project",
    )?;
    let mut rows = stmt.query([wt])?;
    let mut changed = false;
    while let Some(row) = rows.next()? {
        let project: String = row.get(0)?;
        let descriptor = parse(&row.get::<_, String>(1)?).map_err(|_| Error::InvalidQuery)?;
        if descriptor["project"] != project.as_str() {
            return Err(Error::InvalidQuery);
        }
        let runner = descriptor["runnerName"]
            .as_str()
            .ok_or(Error::InvalidQuery)?;
        let entry = object! {"project"=>&project,"runner"=>runner};
        if let Some(stored) = entries
            .iter_mut()
            .find(|v| v["project"] == project.as_str())
        {
            if stored["runner"] == runner {
                continue;
            }
            *stored = entry;
        } else {
            entries.push(entry);
        }
        changed = true;
    }
    if changed {
        tx.execute(
            "INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)",
            params![key, to_string(&Value::Array(entries))],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
