//! Adopt only a whole, independently witnessed scratch result. The inventory
//! transaction records the original run, not a local execution or transition.
use super::*;
use history::Evidence;
use rusqlite::OptionalExtension;
use squeal_engine::outcomes::Known;
use write::{location, outcome, text};

// Only seed vacant files. Even an unverified or stale own set is not ours to
// erase. Check again in the writer, before touching states or failure metadata.
const OCCUPIED: &str = "SELECT 1 FROM checks c CROSS JOIN known_states s
    ON s.worktree_id=? AND s.check_id=c.id
    WHERE c.project=? AND c.test_path=? AND c.kind IN ('file','test') LIMIT 1";

pub(crate) fn lookup(
    tx: &Transaction<'_>,
    target: &str,
    files: &[(TestFileRef, String)],
) -> Result<HashMap<TestFileRef, Known>> {
    let mut evidence = Evidence::new(tx)?;
    let mut occupied = tx.prepare(OCCUPIED)?;
    let mut query = tx.prepare(
        "SELECT worktree_id,run_id FROM results r JOIN checks c ON c.id=r.check_id
        WHERE c.kind='file' AND c.project=? AND c.test_path=? AND r.key=?",
    )?;
    let mut found = HashMap::new();
    for (f, key) in files {
        let source: Option<(String, String)> = query
            .query_row([&f.project, &f.path, key], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        if let Some((wt, id)) = source
            && wt != target
            && !occupied.exists(params![target, f.project, f.path])?
            && let Some(k) = history::read(&mut evidence, &wt, f)?
            && k.run.run_id == id
            && k.run.worktree == wt
            && k.key.as_ref() == Some(key)
        {
            found.insert(f.clone(), k);
        }
    }
    Ok(found)
}

pub(crate) fn adopt(
    tx: &Transaction<'_>,
    wt: &str,
    files: &HashMap<TestFileRef, Known>,
) -> Result<Vec<(TestFileRef, Option<Known>)>> {
    let mut retained = Vec::new();
    if files.is_empty() {
        return Ok(retained);
    }
    let mut evidence = Evidence::new(tx)?;
    // Copy the witnessed snapshot, not the peer's potentially newer state.
    let mut occupied = tx.prepare(OCCUPIED)?;
    // Shared input growth can withdraw a just-published key in this job.
    let mut keyed = tx.prepare(
        "SELECT 1 FROM test_file_keys WHERE worktree_id=? AND project=? AND path=? AND key=?",
    )?;
    let mut writer = write::Writer::new(tx)?;
    let mut insert=tx.prepare("INSERT INTO known_states(worktree_id,check_id,outcome,validity,observed_at,commit_sha,
        origin_kind,origin_worktree,origin_commit,duration_ms,location_path,location_line,location_column,summary,fingerprint)
        VALUES (?1,?2,?3,'current',?4,?5,'inherited',?6,?5,?7,?8,?9,?10,?11,?12)")?;
    let mut failures = metadata::Failures::read(tx, wt)?;
    let mut hits: Vec<_> = files.iter().collect();
    hits.sort_unstable_by_key(|(f, _)| (&f.project, &f.path));
    for (f, k) in hits {
        let p = &k.run;
        if p.worktree == wt || occupied.exists(params![wt, f.project, f.path])? {
            retained.push((f.clone(), history::read(&mut evidence, wt, f)?));
            continue;
        }
        let key = k.key.as_ref().ok_or(rusqlite::Error::InvalidQuery)?;
        if !keyed.exists(params![wt, f.project, f.path, key])? {
            retained.push((f.clone(), None));
            continue;
        }
        failures.applied(f, &k.states, key, &p.run_id, k.recorded_at);
        let mut order = vec![];
        for state in &k.states {
            let id = writer.ensure(f, &state.check, k.recorded_at)?;
            let (path, line, column) = location(state.location.as_ref());
            insert.execute(params![
                wt,
                id,
                outcome(state.outcome),
                p.revision,
                p.commit,
                p.worktree,
                state.duration_ms,
                path,
                line,
                column,
                text(&state.summary),
                text(&state.fingerprint)
            ])?;
            order.push(history::entry(id, state));
        }
        let body = to_string(&squeal_json::object! {
            "run"=>&p.run_id,"revision"=>p.revision,"commit"=>p.commit.as_ref(),
            "dirty"=>p.dirty,"at"=>k.recorded_at,"key"=>k.key.as_ref(),
            "remote"=>k.remote.as_ref(),"order"=>order,"producer"=>&p.worktree,
        });
        history::witness(
            &mut evidence,
            &mut writer.witness,
            wt,
            f,
            &p.run_id,
            &body,
            k.states.len(),
        )?;
    }
    failures.save(tx)?;
    Ok(retained)
}
