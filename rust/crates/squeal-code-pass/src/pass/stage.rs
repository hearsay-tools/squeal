//! Stage large edits and quiet recounts under a reserved worktree id, then publish
//! moves, states, history, edits and the revision cursor as one atomic switch.
use super::{Pass, Round, judge::Judged, matcher, meta::Meta};
use crate::store::Measure;
use rusqlite::Result;

pub(super) fn commit(
    p: &Pass,
    r: &Round,
    j: &Judged,
    files: usize,
    counted: usize,
    meta: &Meta,
) -> Result<()> {
    let w = &p.w;
    let db = r.db;
    let limit = p.part_files.max(1);
    let stage = r.mode != "edit" || files > limit;
    let key = format!("{w} recount");
    let exclude = matcher(&r.policy.coverage_exclude)?;
    if stage {
        db.clear_stage(&key)?;
        for states in j.states.chunks(limit) {
            db.write(|_| {
                for state in states {
                    db.put_state(&key, state)?;
                }
                Ok(())
            })?;
        }
        for edits in j.edited.chunks(limit) {
            db.write(|_| {
                for c in edits {
                    db.mark_edit(&key, c, Measure::Complexity, r.revision, r.at)?;
                }
                Ok(())
            })?;
        }
        for batch in j.transitions.chunks(limit) {
            db.write(|_| {
                for t in batch {
                    db.append(&key, t)?;
                }
                Ok(())
            })?;
        }
    }
    db.write(|_| {
        for &id in &j.gone_files {
            db.remove_file(w, p.paths.get(id))?;
        }
        let mut excluded = std::collections::HashSet::new();
        for (_, to) in &j.moves {
            if exclude.matches(&to.path)
                && !db
                    .states(w, &to.path)?
                    .iter()
                    .any(|s| s.measure != Measure::Complexity)
            {
                excluded.insert(&to.path);
            }
        }
        for (from, to) in &j.moves {
            db.move_check(w, from, to)?;
            if excluded.contains(&to.path) {
                for m in [Measure::Crap, Measure::Uncovered] {
                    db.remove_measure(w, m, Some(&to.path))?;
                }
            }
        }
        for c in &j.removed {
            db.remove_states(w, c)?;
        }
        if !stage || db.adopt_states(w, &key)? != j.states.len() {
            for state in &j.states {
                db.put_state(w, state)?;
            }
            for c in &j.edited {
                db.mark_edit(w, c, Measure::Complexity, r.revision, r.at)?;
            }
        }
        if !stage || db.adopt_transitions(w, &key, j.transitions.len())? != j.transitions.len() {
            for t in &j.transitions {
                db.append(w, t)?;
            }
        }
        meta.finish(p, r, counted)
    })?;
    if stage {
        db.clear_stage(&key)?;
    }
    Ok(())
}
