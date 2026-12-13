use super::*;
use rusqlite::{Error, OptionalExtension};
use squeal_json::{object, parse};

const SCOPE: &str = "worktree_id=?1 AND check_id IN (SELECT id FROM checks WHERE project=?2 AND test_path=?3 AND kind IN ('test','file'))";

/// Withdraw this root's inventory claims, not its membership or history.
/// A late result will classify against NULL too. Only inventory replacement
/// can supply a key again, revalidating matching witnessed states.
/// Return true only if a key or pending phase was withdrawn.
pub(crate) fn invalidate(
    tx: &Transaction<'_>,
    worktree: &str,
    project: Option<&str>,
) -> Result<bool> {
    let keys = "UPDATE test_file_keys SET key=NULL,pending=NULL
                WHERE worktree_id=?1 AND (key IS NOT NULL OR pending IS NOT NULL)";
    let changed = match project {
        Some(name) => tx.execute(&format!("{keys} AND project=?2"), [worktree, name])?,
        None => tx.execute(keys, [worktree])?,
    };
    if changed == 0 && project.is_some() {
        return Ok(false);
    }
    let (stale, _) = classify(Outcome::Pass, None, None, None);
    let (unknown, _) = classify(Outcome::Unknown, None, None, None);
    tx.execute(
        "UPDATE known_states SET validity=CASE WHEN outcome='unknown' THEN ?3 ELSE ?2 END,
         pending_phase=NULL WHERE worktree_id=?1
         AND (validity IN ('current','pending') OR pending_phase IS NOT NULL)
         AND EXISTS (SELECT 1 FROM checks WHERE id=known_states.check_id AND kind IN ('test','file')
                     AND (?4 IS NULL OR project=?4))",
        params![worktree, stale, unknown, project],
    )?;
    Ok(changed > 0)
}

/// After replacing test_file_keys, before committing that same transaction.
/// No result lookup: shared rows can have the same timestamp and owner-independent key.
pub fn reclassify(tx: &Transaction<'_>, worktree: &str, delisted: &[TestFileRef]) -> Result<()> {
    let mut evidence = history::Evidence::new(tx)?;
    let mut remove = tx.prepare(&format!("DELETE FROM known_states WHERE {SCOPE}"))?;
    for f in delisted {
        remove.execute(params![worktree, f.project, f.path])?;
        tx.prepare("DELETE FROM meta WHERE key=?")?
            .execute([history::name(worktree, f)])?;
    }
    let validity = "CASE WHEN outcome='unknown' THEN ?5 ELSE ?4 END";
    let mut update = tx.prepare(&format!(
        "UPDATE known_states SET validity={validity},pending_phase=?6
         WHERE {SCOPE} AND (validity IS NOT {validity} OR pending_phase IS NOT ?6)"
    ))?;
    let mut stmt = tx.prepare(history::FILES)?;
    let mut files = stmt.query([worktree])?;
    while let Some(row) = files.next()? {
        let file = TestFileRef {
            project: row.get(0)?,
            path: row.get(1)?,
        };
        let key: Option<String> = row.get(2)?;
        let pending: Option<String> = row.get(3)?;
        let prior = evidence.verified(worktree, &file, |_| Ok(()))?;
        let (validity, phase) = classify(
            Outcome::Pass,
            prior.as_ref().and_then(|p| p["key"].as_str()),
            key.as_deref(),
            pending.as_deref(),
        );
        let (unknown, _) = classify(Outcome::Unknown, None, key.as_deref(), pending.as_deref());
        update.execute(params![
            worktree,
            file.project,
            file.path,
            validity,
            unknown,
            phase
        ])?;
    }
    runners(tx, worktree)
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
