//! Judge all parts together. Moves are paired before removals, same file first,
//! then SQLite BINARY order, independent of how the edit is partitioned.
use super::{Entry, Id, Pass, Round};
use crate::{
    count::{CodeRange, FileCount, FunctionCount},
    store::{CodeCheck, CodeFile, CodeState, Measure, Outcome, Transition},
};
use rusqlite::Result;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct Judged {
    pub gone_files: Vec<Id>,
    pub moves: Vec<(CodeCheck, CodeCheck)>,
    pub removed: Vec<CodeCheck>,
    pub edited: Vec<CodeCheck>,
    pub states: Vec<CodeState>,
    pub transitions: Vec<Transition>,
    pub coverage_removals: usize,
}
/// A missing token belongs to the function ending at it, not to one starting there.
pub fn overlaps(a: CodeRange, b: CodeRange) -> bool {
    let start = (a.start_line, a.start_column);
    let end = (a.end_line, a.end_column);
    let left = (b.start_line, b.start_column);
    let right = (b.end_line, b.end_column);
    start < right
        && if left == right {
            left <= end
        } else {
            left < end
        }
}
fn check(path: &str, f: &FunctionCount) -> CodeCheck {
    CodeCheck {
        path: path.into(),
        qualified_name: f.qualified_name.clone(),
        occurrence: f.occurrence,
    }
}
#[derive(Default)]
struct Before {
    states: HashMap<CodeCheck, CodeState>,
    bodies: HashMap<CodeCheck, String>,
    coverage: Vec<CodeState>,
    quiet: HashSet<Id>,
}
fn before(p: &Pass, r: &Round, entries: &[Entry]) -> Result<Before> {
    let mut old = Before::default();
    for e in entries {
        let path = p.paths.get(e.id);
        if e.quiet {
            old.quiet.insert(e.id);
        }
        let mut blobs = HashSet::new();
        for state in r.db.states(path) {
            if state.measure != Measure::Complexity {
                if state.outcome == Outcome::Fail && !e.quiet {
                    old.coverage.push(state.clone());
                }
                continue;
            }
            // A failed attempt can leave files ahead of the state: always use the state's blob.
            if !e.quiet
                && blobs.insert(state.blob.clone())
                && let Some(language) = super::Language::of(path)
                && let Some(row) = r.db.count(&state.blob, language)
            {
                let count = row.decode()?;
                for f in count.functions {
                    old.bodies.insert(check(path, &f), f.body_hash);
                }
            }
            old.states.insert(state.check.clone(), state.clone());
        }
    }
    Ok(old)
}
fn order(id: &CodeCheck) -> (&str, &str, i64) {
    (&id.path, &id.qualified_name, id.occurrence)
}
fn gone(p: &Pass, old: &Before, entries: &[Entry]) -> Vec<CodeCheck> {
    let mut keys: HashSet<_> = old.states.keys().cloned().collect();
    for e in entries {
        if let Some(count) = &e.count {
            for f in &count.functions {
                keys.remove(&check(p.paths.get(e.id), f));
            }
        }
    }
    let mut gone: Vec<_> = keys.into_iter().collect();
    gone.sort_by(|a, b| order(a).cmp(&order(b)));
    gone
}
fn outcome(cc: i64, threshold: i64) -> Outcome {
    if cc > threshold {
        Outcome::Fail
    } else {
        Outcome::Pass
    }
}
fn judged(count: &FileCount, f: &FunctionCount, threshold: i64) -> Outcome {
    if count.errors.iter().any(|&err| overlaps(f.range, err)) {
        Outcome::Unknown
    } else {
        outcome(f.complexity, threshold)
    }
}
/// Whether the stored rows of `file` are what judging it again would write,
/// but for the revision. The files row alone does not say so: it is written
/// also for a file that could not be counted, whose states are then older.
pub(super) fn settled(r: &Round, file: &CodeFile) -> Result<bool> {
    let same = r.db.files.get(&file.path).is_some_and(|old| {
        let revision = file.revision;
        CodeFile {
            revision,
            ..old.clone()
        } == *file
    });
    if !same {
        return Ok(false);
    }
    let states: HashMap<_, _> = (r.db.states(&file.path).iter())
        .filter(|s| s.measure == Measure::Complexity)
        .map(|s| (&s.check, s))
        .collect();
    if file.too_big {
        return Ok(states.is_empty());
    }
    let row = super::Language::of(&file.path).and_then(|lang| r.db.count(&file.blob, lang));
    let Some(count) = row.map(|row| row.decode()).transpose()? else {
        return Ok(false);
    };
    let threshold = r.policy.threshold;
    Ok(count.functions.len() == states.len()
        && count.functions.iter().all(|f| {
            states.get(&check(&file.path, f)).is_some_and(|s| {
                s.blob == file.blob
                    && s.value == Some(f.complexity as f64)
                    && s.threshold == Some(threshold as f64)
                    && s.outcome == judged(&count, f, threshold)
            })
        }))
}

pub(super) fn judge(p: &Pass, r: &Round, entries: &[Entry]) -> Result<Judged> {
    let mut old = before(p, r, entries)?;
    let mut result = Judged {
        gone_files: entries
            .iter()
            .filter(|e| e.file.is_none())
            .map(|e| e.id)
            .collect(),
        ..Default::default()
    };
    let gone = gone(p, &old, entries);
    let mut available = HashMap::<_, Vec<_>>::new();
    for key in &gone {
        if let Some(hash) = old.bodies.get(key) {
            available.entry(hash).or_default().push(key);
        }
    }
    let mut moved = HashSet::new();
    for e in entries {
        let Some(count) = &e.count else { continue };
        for f in &count.functions {
            let id = check(p.paths.get(e.id), f);
            let mut was = old.states.get(&id);
            if was.is_none()
                && !e.quiet
                && let Some(list) = available.get_mut(&f.body_hash)
                && !list.is_empty()
            {
                let pos = list.iter().position(|key| key.path == id.path).unwrap_or(0);
                let from = list.remove(pos);
                moved.insert(from.clone());
                result.moves.push((from.clone(), id.clone()));
                was = old.states.get(from);
            } else if !e.quiet
                && !p.committed.contains(&e.id)
                && old.bodies.get(&id).is_some_and(|b| *b != f.body_hash)
            {
                result.edited.push(id.clone());
            }
            let value = f.complexity;
            let now = judged(count, f, r.policy.threshold);
            let state = CodeState {
                check: id,
                measure: Measure::Complexity,
                outcome: now,
                value: Some(value as f64),
                threshold: Some(r.policy.threshold as f64),
                counted_at: r.revision,
                blob: count.blob.clone(),
                changed_at: was
                    .filter(|s| s.outcome == now)
                    .map_or(r.revision, |s| s.changed_at),
            };
            if !e.quiet
                && e.edited_under.is_none_or(|t| outcome(value, t) == now)
                && let Some(t) = Transition::crossing(was, &state, r.at)
            {
                result.transitions.push(t);
            }
            result.states.push(state);
        }
    }
    let mut removed = HashSet::new();
    for id in gone {
        if moved.contains(&id) {
            continue;
        }
        let state = &old.states[&id];
        if state.outcome == Outcome::Fail && !old.quiet.contains(&p.paths.index[id.path.as_str()]) {
            result
                .transitions
                .push(Transition::removed(state, r.revision, r.at));
        }
        removed.insert(id.clone());
        result.removed.push(id);
    }
    old.coverage
        .sort_by(|a, b| order(&a.check).cmp(&order(&b.check)));
    let mut transitions: Vec<_> = old
        .coverage
        .iter()
        .filter(|s| removed.contains(&s.check))
        .map(|s| Transition::removed(s, r.revision, r.at))
        .collect();
    result.coverage_removals = transitions.len();
    transitions.append(&mut result.transitions);
    result.transitions = transitions;
    Ok(result)
}
