//! Adopt only a whole result: another worktree's by its witness, or a pass by
//! its rows at the key once the witness is of a later run (032-657), and our own
//! earlier one by its rows too (032-655). The inventory transaction
//! records the original run, not a new one. What it changes here is a
//! transition of this worktree, once, as from a run (032-649).
use super::*;
use crate::inventory::witness::{Batch, Image};
use history::Evidence;
use rusqlite::{OptionalExtension, Statement};
use squeal_engine::outcomes::{Known, transitions};
use squeal_keys::volatile::TempRoots;
use std::collections::HashSet;
use write::{location, outcome, text};

// An own set gives way to another key's if its witness says which key that
// was. Without a proof (stable wrote it since) it gives way only if it holds
// no failure: that can be of this very content, and only a run here ends it
// (032-1223). Check again in the writer, before touching states or failure
// metadata. NULL if there is no set.
const OCCUPIED: &str = "SELECT max(s.outcome='fail') FROM checks c CROSS JOIN known_states s
    ON s.worktree_id=? AND s.check_id=c.id
    WHERE c.project=? AND c.test_path=? AND c.kind IN ('file','test')";

// 032-1133. Only a hit that this inventory actually takes counts as
// use. Do not warm a replacement published since the lookup. Seek by
// key, not run (which can hold thousands of files). The guard is shared
// by all worktrees, as in store/repos/results.ts (024 D5).
const TOUCH: &str = "UPDATE results INDEXED BY results_by_key SET last_used_at=?1
    WHERE key=?2 AND run_id=?3 AND last_used_at<?4";

enum Own {
    Vacant,
    Older(Known),
    /// Rows that nothing here vouches for, and none is a failure.
    Unproved,
    Stays(Option<Known>),
}

impl Own {
    /// Beside an unproved set, a stored failure is as open as the set: a run
    /// says which of them holds.
    fn yields_to(&self, k: &Known) -> bool {
        !matches!(self, Self::Unproved) || k.states.iter().all(|s| s.outcome != Outcome::Fail)
    }
}

fn own(
    evidence: &mut Evidence<'_>,
    occupied: &mut Statement<'_>,
    wt: &str,
    f: &TestFileRef,
    key: &str,
) -> Result<Own> {
    let failed: Option<bool> = occupied.query_row(params![wt, f.project, f.path], |r| r.get(0))?;
    let Some(failed) = failed else {
        return Ok(Own::Vacant);
    };
    Ok(match history::read(evidence, wt, f)? {
        Some(k) if k.key.as_deref() != Some(key) => Own::Older(k),
        None if !failed => Own::Unproved,
        k => Own::Stays(k),
    })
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
    let mut earlier = stored::Stored::new(tx)?;
    let mut found = HashMap::new();
    for (f, key) in files {
        let source: Option<(String, String)> = query
            .query_row([&f.project, &f.path, key], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        let Some((wt, id)) = source else { continue };
        let own = own(&mut evidence, &mut occupied, target, f, key)?;
        if let Own::Stays(_) = own {
            continue;
        }
        let known = if wt == target {
            earlier.read(target, f, key)?
        } else {
            match history::read(&mut evidence, &wt, f)? {
                Some(k) if k.key.as_ref() == Some(key) => {
                    (k.run.run_id == id && k.run.worktree == wt).then_some(k)
                }
                _ => earlier.pass(&wt, f, key)?,
            }
        };
        if let Some(k) = known.filter(|k| own.yields_to(k)) {
            found.insert(f.clone(), k);
        }
    }
    Ok(found)
}

/// The files that kept what they had, with that, and the news of the others.
pub(crate) type Adopted = (Vec<(TestFileRef, Option<Known>)>, Vec<Notification>);

/// Files whose rows this transaction wrote with their proof, for the very key
/// that the file has now. They are current as they are (032-1390).
pub(crate) type Proven = HashSet<TestFileRef>;

#[cfg(test)]
pub(crate) fn adopt(
    tx: &Transaction<'_>,
    wt: &str,
    files: &HashMap<TestFileRef, Known>,
    revision: i64,
    at: i64,
) -> Result<Adopted> {
    adopt_inventory(tx, wt, files, revision, at, false, &HashSet::new())
}

#[cfg(test)]
pub(crate) fn adopt_inventory(
    tx: &Transaction<'_>,
    wt: &str,
    files: &HashMap<TestFileRef, Known>,
    revision: i64,
    at: i64,
    tentative: bool,
    payable: &HashSet<TestFileRef>,
) -> Result<Adopted> {
    Ok(take_over(tx, wt, files, (revision, at), tentative, payable)?.0)
}

pub(crate) fn take_over(
    tx: &Transaction<'_>,
    wt: &str,
    files: &HashMap<TestFileRef, Known>,
    (revision, at): (i64, i64),
    tentative: bool,
    payable: &HashSet<TestFileRef>,
) -> Result<(Adopted, Proven)> {
    let (mut retained, mut notes) = (Vec::new(), Vec::new());
    let mut proven = Proven::new();
    if files.is_empty() {
        return Ok(((retained, notes), proven));
    }
    let mut images = Batch::new();
    let mut evidence = Evidence::new(tx)?;
    // Copy the witnessed snapshot, not the peer's potentially newer state.
    let mut occupied = tx.prepare(OCCUPIED)?;
    // Shared input growth can withdraw a just-published key in this job.
    let mut keyed = tx.prepare(
        "SELECT pending IS 'queued' FROM test_file_keys
         WHERE worktree_id=? AND project=? AND path=? AND key=?",
    )?;
    let mut settle = tx.prepare(
        "UPDATE main.test_file_keys SET pending=NULL WHERE worktree_id=? AND project=? AND path=?
         AND key=? AND revision=? AND pending='queued'",
    )?;
    let mut touch = tx.prepare(TOUCH)?;
    let before = at.saturating_sub(3_600_000).max(0);
    let mut writer = write::Writer::new(tx)?;
    let roots = TempRoots::new(&["/tmp"]);
    let mut insert=tx.prepare("INSERT INTO main.known_states(worktree_id,check_id,outcome,validity,observed_at,commit_sha,
        origin_kind,origin_worktree,origin_commit,duration_ms,location_path,location_line,location_column,summary,fingerprint)
        VALUES (?1,?2,?3,'current',?4,?5,?13,?6,iif(?6 IS NULL,NULL,?5),?7,?8,?9,?10,?11,?12)
        ON CONFLICT(worktree_id,check_id) DO UPDATE SET
        outcome=excluded.outcome,validity='current',pending_phase=NULL,observed_at=excluded.observed_at,
        commit_sha=excluded.commit_sha,origin_kind=excluded.origin_kind,origin_worktree=excluded.origin_worktree,
        origin_commit=excluded.origin_commit,duration_ms=excluded.duration_ms,
        location_path=excluded.location_path,location_line=excluded.location_line,
        location_column=excluded.location_column,summary=excluded.summary,fingerprint=excluded.fingerprint")?;
    let mut failures = metadata::Failures::read(tx, wt)?;
    let mut answered = HashSet::new();
    let mut hits: Vec<_> = files.iter().collect();
    hits.sort_unstable_by_key(|(f, _)| (&f.project, &f.path));
    for (f, k) in hits {
        let p = &k.run;
        let key = k.key.as_ref().ok_or(rusqlite::Error::InvalidQuery)?;
        let settles = |answer: &Known| {
            !tentative
                && !key.is_empty()
                && answer.key.as_ref() == Some(key)
                && answer.states.iter().any(|s| s.check == Check::File)
                && answer.states.iter().all(|s| {
                    s.outcome != Outcome::Unknown
                        && (answer.run.worktree == wt || s.outcome != Outcome::Fail)
                })
        };
        let own = own(&mut evidence, &mut occupied, wt, f, key)?;
        if !own.yields_to(k) {
            retained.push((f.clone(), None));
            continue;
        }
        let mut replaces = true;
        let old = match own {
            Own::Stays(kept) => {
                // The writer's witness won the race with lookup. The planner
                // will cache that answer, not the rejected candidate.
                if payable.contains(f) && kept.as_ref().is_some_and(settles) {
                    settle.execute(params![wt, f.project, f.path, key, revision])?;
                }
                retained.push((f.clone(), kept));
                continue;
            }
            Own::Vacant => {
                replaces = false;
                None
            }
            // A pass without a proof is no fix: it counts as unknown (032-962).
            Own::Unproved => None,
            Own::Older(k) => Some(k),
        };
        let ours = p.worktree == wt;
        // 018 D4: no kind and the import mark, not a peer worktree.
        let origin = if ours {
            Some("own")
        } else if imported::id(&p.run_id).is_some() {
            None
        } else {
            Some("inherited")
        };
        // A clean-up can drop the run after the look-up: a result needs it.
        let queued = keyed
            .query_row(params![wt, f.project, f.path, key], |r| r.get::<_, bool>(0))
            .optional()?;
        let (Some(queued), Some(sum)) = (queued, evidence.run_sum(&p.run_id)?) else {
            retained.push((f.clone(), None));
            continue;
        };
        touch.execute(params![at, key, p.run_id, before])?;
        // 032-1130: capture kept this miss queued before the writer knew
        // whether it could take the engine's hit. No further inventory is
        // due after publish settles it. A tentative list proves no debt.
        if queued && settles(k) {
            settle.execute(params![wt, f.project, f.path, key, revision])?;
        }
        failures.applied(f, &k.states, key, &p.run_id, k.recorded_at);
        answered.insert(f);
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
                (!ours).then_some(&p.worktree),
                state.duration_ms,
                path,
                line,
                column,
                text(&state.summary),
                text(&state.fingerprint),
                origin
            ])?;
            order.push(history::entry(id, state));
            ids.push(id);
        }
        if replaces {
            write::Writer::retire(tx, wt, f, &ids)?;
        }
        if old.is_some() || ours {
            let before = old.as_ref().map_or(&[][..], |k| &k.states);
            for t in transitions(before, &k.states, &roots) {
                let id = writer.ensure(f, &t.check, k.recorded_at)?;
                notes.push(writer.append((wt, revision, at), f, id, &t)?);
            }
        }
        let body = to_string(&squeal_json::object! {
            "run"=>&p.run_id,"revision"=>p.revision,"commit"=>p.commit.as_ref(),
            "dirty"=>p.dirty,"at"=>k.recorded_at,"key"=>k.key.as_ref(),
            "remote"=>k.remote.as_ref(),"order"=>order,"producer"=>&p.worktree,
        });
        let (mut image, mut whole) = (Image::default(), true);
        let (name, witness) = history::witness_of(
            &mut evidence,
            &mut writer.witness,
            (wt, f),
            &p.run_id,
            &body,
            k.states.len(),
            |row| {
                whole = whole && image.capture(row)?;
                Ok(())
            },
        )?;
        // The proof is at the key of the file, whatever run is asked for. Only
        // an unknown outcome still needs its class.
        if k.states.iter().all(|s| s.outcome != Outcome::Unknown) {
            proven.insert(f.clone());
        }
        if whole {
            (image.run, image.sum) = (p.run_id.clone(), sum);
            (image.witness, image.key) = (witness, k.key.clone());
            images.save(name, image);
        }
    }
    images.finish_beside();
    failures.save(tx)?;
    if !answered.is_empty() {
        unresolved::answered(tx, wt, &answered)?;
    }
    Ok(((retained, notes), proven))
}
