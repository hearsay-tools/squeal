//! The sections counted from the states and keys: `breakdown`, `inherited`
//! (`src/core/status/snapshot.ts`), the pending files by phase (`pendingPhasesOf`,
//! `pendingTestFilesOf`, `src/core/status/phase-files.ts`) and `knownFailureCounts`
//! (`src/core/status/checks.ts`).

use std::collections::{HashMap, HashSet};

use squeal_code::Collation;
use squeal_json::{Object, Value};
use squeal_store::repos::worktree;
use squeal_store::{Snapshot, StoreError};

use crate::header::file_phases;
use crate::model::{KeyRow, Kind, Origin, Phase, TestFileRef, Validity, by_phase, outcome_counts};
use crate::states::{WorktreeStates, class_of, phases_of};

/// `breakdown`: checks by outcome and by phase, and the test files without checks.
pub fn breakdown(
    states: &WorktreeStates,
    keys: &[KeyRow],
    running: &HashSet<String>,
    on_request: &HashSet<String>,
) -> Value {
    let phases = file_phases(keys);
    let mut current = [0i64; 4];
    let mut file_level = [0i64; 4];
    for g in &states.groups {
        if g.kind == Kind::Setup || g.validity != Validity::Current {
            continue;
        }
        current[g.outcome.index()] += g.count;
        if g.kind == Kind::File {
            file_level[g.outcome.index()] += g.count;
        }
    }
    // (queued, running, onRequest)
    let mut pending = (0i64, 0i64, 0i64);
    let mut file_pending = (0i64, 0i64, 0i64);
    for (id, file) in &states.files {
        let held = running.contains(id);
        let asked = on_request.contains(id);
        for kind in [Kind::Test, Kind::File] {
            let (queued, run) = phases_of(
                file.pending[kind.index()],
                held,
                phases.get(id).copied().flatten(),
            );
            let add = |p: &mut (i64, i64, i64)| {
                if asked {
                    p.2 += queued;
                } else {
                    p.0 += queued;
                }
                p.1 += run;
            };
            add(&mut pending);
            if kind == Kind::File {
                add(&mut file_pending);
            }
        }
    }
    let with_checks = |id: &str| states.file(id).is_some_and(|f| f.checks.count > 0);
    let without: Vec<&KeyRow> = keys
        .iter()
        .filter(|k| !with_checks(&k.test_file.id()))
        .collect();
    let without_running = without
        .iter()
        .filter(|k| {
            k.pending == Some(Phase::Running)
                || (k.pending.is_some() && running.contains(&k.test_file.id()))
        })
        .count();
    let mut o = Object::new();
    o.insert("currentByOutcome", outcome_counts(&current));
    o.insert(
        "pendingByPhase",
        by_phase([("queued", pending.0), ("running", pending.1)], pending.2),
    );
    o.insert("fileLevelByOutcome", outcome_counts(&file_level));
    o.insert(
        "fileLevelByPhase",
        by_phase(
            [("queued", file_pending.0), ("running", file_pending.1)],
            file_pending.2,
        ),
    );
    o.insert("testFiles", keys.len() as i64);
    o.insert("testFilesWithoutChecks", without.len() as i64);
    o.insert("testFilesWithoutChecksRunning", without_running as i64);
    Value::Object(o)
}

/// `inheritedSources`: current inherited results by source worktree and commit, largest first.
pub fn inherited(
    s: &Snapshot<'_>,
    states: &WorktreeStates,
    collation: &Collation,
) -> Result<Value, StoreError> {
    // (worktreeId, commit) -> (count, fileLevelCount), in first-seen order.
    let mut groups: Vec<((String, Option<String>), i64, i64)> = Vec::new();
    let mut count = 0;
    for g in &states.groups {
        let Some(Origin::Inherited {
            worktree_id,
            commit,
        }) = &g.origin
        else {
            continue;
        };
        if g.validity != Validity::Current {
            continue;
        }
        count += g.count;
        let id = (worktree_id.clone(), commit.clone());
        let at = match groups.iter().position(|(seen, _, _)| *seen == id) {
            Some(at) => at,
            None => {
                groups.push((id, 0, 0));
                groups.len() - 1
            }
        };
        groups[at].1 += g.count;
        if g.kind == Kind::File {
            groups[at].2 += g.count;
        }
    }
    let commit_text = |c: &Option<String>| c.clone().unwrap_or_else(|| "null".to_owned());
    groups.sort_by(|(a, an, _), (b, bn, _)| {
        bn.cmp(an)
            .then_with(|| collation.compare(&a.0, &b.0))
            .then_with(|| collation.compare(&commit_text(&a.1), &commit_text(&b.1)))
    });
    let mut sources = Vec::new();
    for ((worktree_id, commit), n, file_level) in groups {
        let root = worktree(s, &worktree_id)?.map(|w| w.root);
        let mut o = Object::new();
        o.insert("worktreeId", worktree_id);
        o.insert("worktreeRoot", root);
        o.insert("commit", commit);
        o.insert("count", n);
        o.insert("fileLevelCount", file_level);
        sources.push(Value::Object(o));
    }
    Ok(squeal_json::object! { "count" => count, "sources" => Value::Array(sources) })
}

/// A pending file and its phase (`pendingPhasesOf`'s entries), in key order.
pub type PendingPhases = Vec<(String, TestFileRef, Phase)>;

/// `pendingPhasesOf`: each listed file that is pending, running while an open run holds it, it is
/// running, or one of its checks is.
pub fn pending_phases(
    states: &WorktreeStates,
    keys: &[KeyRow],
    open: &HashSet<String>,
) -> PendingPhases {
    let mut phases: PendingPhases = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    for row in keys {
        let id = row.test_file.id();
        let own = states.file(&id).map(|f| &f.checks);
        if class_of(Some(row), own) != Validity::Pending {
            continue;
        }
        let runs = open.contains(&id)
            || row.pending == Some(Phase::Running)
            || own.is_some_and(|o| o.running);
        let phase = if runs { Phase::Running } else { Phase::Queued };
        match at.get(&id) {
            Some(&i) => phases[i] = (id, row.test_file.clone(), phase),
            None => {
                at.insert(id.clone(), phases.len());
                phases.push((id, row.test_file.clone(), phase));
            }
        }
    }
    phases
}

/// How many files each phase lists.
const PHASE_FILES_LISTED: usize = 100;

/// `pendingTestFilesOf`: the pending files by phase, each list sorted and cut.
pub fn pending_test_files(
    phases: &PendingPhases,
    on_request: &HashSet<String>,
    collation: &Collation,
) -> Value {
    let mut running = Vec::new();
    let mut queued = Vec::new();
    let mut held = Vec::new();
    for (id, file, phase) in phases {
        if *phase == Phase::Running {
            running.push(file);
        } else if on_request.contains(id) {
            held.push(file);
        } else {
            queued.push(file);
        }
    }
    let listed = |mut files: Vec<&TestFileRef>| {
        files.sort_by(|a, b| collation.compare(&a.id(), &b.id()));
        let omitted = files.len().saturating_sub(PHASE_FILES_LISTED) as i64;
        files.truncate(PHASE_FILES_LISTED);
        squeal_json::object! {
            "files" => Value::Array(files.into_iter().map(TestFileRef::json).collect()),
            "omitted" => omitted,
        }
    };
    let has_held = !held.is_empty();
    let mut o = Object::new();
    o.insert("running", listed(running));
    o.insert("queued", listed(queued));
    if has_held {
        o.insert("onRequest", listed(held));
    }
    Value::Object(o)
}

/// `knownFailureCounts`: the failures by validity, any but current and pending counted stale.
pub fn known_failure_counts(validities: &[Validity]) -> Value {
    let count = |f: &dyn Fn(Validity) -> bool| validities.iter().filter(|v| f(**v)).count() as i64;
    squeal_json::object! {
        "current" => count(&|v| v == Validity::Current),
        "pending" => count(&|v| v == Validity::Pending),
        "stale" => count(&|v| v != Validity::Current && v != Validity::Pending),
    }
}
