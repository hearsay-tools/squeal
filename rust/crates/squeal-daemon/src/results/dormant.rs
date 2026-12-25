//! Adopt only a whole, independently witnessed scratch result. The inventory
//! transaction records the original run, not a local execution. A recovery that
//! it brings is a transition of this worktree, once, as from a run (032-649).
use super::*;
use history::Evidence;
use rusqlite::{OptionalExtension, Statement};
use squeal_engine::outcomes::{Kind, Known};
use write::{location, outcome, text};

// An own set gives way only to another key's, and only if its witness says
// which key that was. Check again in the writer, before touching states or
// failure metadata.
const OCCUPIED: &str = "SELECT 1 FROM checks c CROSS JOIN known_states s
    ON s.worktree_id=? AND s.check_id=c.id
    WHERE c.project=? AND c.test_path=? AND c.kind IN ('file','test') LIMIT 1";

enum Own {
    Vacant,
    Older(Known),
    Stays(Option<Known>),
}

fn own(
    evidence: &mut Evidence<'_>,
    occupied: &mut Statement<'_>,
    wt: &str,
    f: &TestFileRef,
    key: &str,
) -> Result<Own> {
    if !occupied.exists(params![wt, f.project, f.path])? {
        return Ok(Own::Vacant);
    }
    Ok(match history::read(evidence, wt, f)? {
        Some(k) if k.key.as_deref() != Some(key) => Own::Older(k),
        k => Own::Stays(k),
    })
}

/// A failure is never taken over here (001-170), so nothing else is news.
fn recoveries(old: &[State], new: &[State]) -> Vec<Transition> {
    let failed = |s: &&State| s.outcome == Outcome::Fail;
    let failed: HashMap<_, _> = old.iter().filter(failed).map(|s| (&s.check, s)).collect();
    let passes = new.iter().filter(|s| s.outcome == Outcome::Pass);
    passes
        .filter_map(|s| {
            let old = failed.get(&s.check)?;
            Some(Transition {
                kind: Kind::FailToPass,
                check: s.check.clone(),
                from: Some(old.outcome),
                to: s.outcome,
                from_fingerprint: old.fingerprint.clone(),
                to_fingerprint: s.fingerprint.clone(),
            })
        })
        .collect()
}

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
            && !matches!(
                own(&mut evidence, &mut occupied, target, f, key)?,
                Own::Stays(_)
            )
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

/// The files that kept what they had, with that, and the news of the others.
pub(crate) type Adopted = (Vec<(TestFileRef, Option<Known>)>, Vec<Notification>);

pub(crate) fn adopt(
    tx: &Transaction<'_>,
    wt: &str,
    files: &HashMap<TestFileRef, Known>,
    revision: i64,
    at: i64,
) -> Result<Adopted> {
    let (mut retained, mut notes) = (Vec::new(), Vec::new());
    if files.is_empty() {
        return Ok((retained, notes));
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
        VALUES (?1,?2,?3,'current',?4,?5,'inherited',?6,?5,?7,?8,?9,?10,?11,?12)
        ON CONFLICT(worktree_id,check_id) DO UPDATE SET
        outcome=excluded.outcome,validity='current',pending_phase=NULL,observed_at=excluded.observed_at,
        commit_sha=excluded.commit_sha,origin_kind='inherited',origin_worktree=excluded.origin_worktree,
        origin_commit=excluded.origin_commit,duration_ms=excluded.duration_ms,
        location_path=excluded.location_path,location_line=excluded.location_line,
        location_column=excluded.location_column,summary=excluded.summary,fingerprint=excluded.fingerprint")?;
    let mut failures = metadata::Failures::read(tx, wt)?;
    let mut hits: Vec<_> = files.iter().collect();
    hits.sort_unstable_by_key(|(f, _)| (&f.project, &f.path));
    for (f, k) in hits {
        let p = &k.run;
        let key = k.key.as_ref().ok_or(rusqlite::Error::InvalidQuery)?;
        let old = match own(&mut evidence, &mut occupied, wt, f, key)? {
            Own::Stays(kept) => {
                retained.push((f.clone(), kept));
                continue;
            }
            Own::Vacant => None,
            Own::Older(k) => Some(k),
        };
        if p.worktree == wt {
            retained.push((f.clone(), old));
            continue;
        }
        if !keyed.exists(params![wt, f.project, f.path, key])? {
            retained.push((f.clone(), None));
            continue;
        }
        failures.applied(f, &k.states, key, &p.run_id, k.recorded_at);
        let (mut order, mut ids) = (vec![], vec![]);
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
            ids.push(id);
        }
        if let Some(old) = &old {
            write::Writer::retire(tx, wt, f, &ids)?;
            for t in recoveries(&old.states, &k.states) {
                let id = writer.ensure(f, &t.check, k.recorded_at)?;
                notes.push(writer.append((wt, revision, at), f, id, &t)?);
            }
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
    Ok((retained, notes))
}
