//! Why a saved result is none of the files as they are now: which of the test's
//! inputs changed since (032-1266). The answer names inputs, never their values.
use super::*;
use rusqlite::OptionalExtension;
use squeal_keys::files::{GIT_COMMIT_PATH, GIT_CONFIG_PATH, GIT_HEAD_PATH};
use squeal_states::model::KeyRow;
use squeal_store::Snapshot;
use std::collections::{BTreeSet, HashSet};

/// A broad edit leaves many files stale, for the same reason.
const FILES: usize = 50;
const NAMES: usize = 3;
const SINCE: &str = "; changed since then: ";

/// A saved result, and which of the inputs of its test changed after it.
struct Saved {
    at: i64,
    revision: i64,
    inputs: HashSet<String>,
    changed: BTreeSet<(u8, String)>,
}

pub(super) fn explain(store: &Store, mut answer: Answer) -> Answer {
    let files = answer.selected.files.iter_mut();
    let stale = files.filter(|f| f.state == Validity::Stale);
    let mut stale: Vec<_> = stale.take(FILES).collect();
    if stale.is_empty() {
        return answer;
    }
    let read = store.now(|db| {
        let rows: Vec<_> = stale.iter().map(|f| &f.row).collect();
        whys(db, &store.id, &rows).map_err(|e| db.error(e))
    });
    // Without an answer, the text says less.
    for (f, why) in stale.iter_mut().zip(read.unwrap_or_default()) {
        f.why = why;
    }
    answer
}

fn whys(db: &Snapshot<'_>, wt: &str, rows: &[&KeyRow]) -> rusqlite::Result<Vec<Option<String>>> {
    let conn = db.connection();
    // The order of the join: a worktree can have more than 100,000 results.
    let mut last = conn.prepare(
        "SELECT max(r.recorded_at),r.revision,t.closure_paths FROM checks c
         CROSS JOIN results r ON r.worktree_id=?1 AND r.check_id=c.id
         CROSS JOIN test_files t ON t.project=c.project AND t.path=c.test_path
         WHERE c.project=?2 AND c.test_path=?3 AND c.kind='file' GROUP BY c.id",
    )?;
    let mut saved = vec![];
    for row in rows {
        let file = &row.test_file;
        let read = last.query_row((wt, &file.project, &file.path), |r| {
            let raw: String = r.get(2)?;
            let list = squeal_json::parse(&raw).unwrap_or(Value::Null);
            let inputs = strings(&list).chain([file.path.clone()]).collect();
            Ok(Saved {
                at: r.get(0)?,
                revision: r.get(1)?,
                inputs,
                changed: BTreeSet::new(),
            })
        });
        saved.push(read.optional()?);
    }
    let Some(first) = saved.iter().flatten().map(|s| s.at).min() else {
        return Ok(vec![]);
    };
    let moves = db.meta(&format!("{}{wt}", squeal_store::GIT_MOVES));
    let moves = moves.ok().flatten();
    let moves = moves.and_then(|raw| squeal_json::parse(&raw).ok());
    for (name, words) in [
        (GIT_CONFIG_PATH, "the Git config file of the repository"),
        (GIT_HEAD_PATH, "the checked-out branch"),
        (GIT_COMMIT_PATH, "the commit of the branch"),
    ] {
        let moved = moves.as_ref().and_then(|m| m[name].as_i64());
        for s in saved.iter_mut().flatten() {
            if s.inputs.contains(name) && moved.is_some_and(|moved| moved >= s.at) {
                s.changed.insert((0, words.into()));
            }
        }
    }
    let mut later = conn.prepare(
        "SELECT created_at,changes FROM revisions
         WHERE worktree_id=?1 AND created_at>?2 AND trigger<>'start'",
    )?;
    let mut later = later.query((wt, first))?;
    while let Some(row) = later.next()? {
        let (at, raw): (i64, String) = (row.get(0)?, row.get(1)?);
        let changes = squeal_json::parse(&raw).unwrap_or(Value::Null);
        for change in list(&changes) {
            let path = s(&change["path"]);
            for s in saved.iter_mut().flatten() {
                if at > s.at && s.inputs.contains(path) {
                    s.changed.insert((1, path.to_owned()));
                }
            }
        }
    }
    Ok(saved.iter().map(|s| s.as_ref().map(told)).collect())
}

fn told(saved: &Saved) -> String {
    let names = saved.changed.iter().map(|(_, name)| name.as_str());
    let mut told: Vec<_> = names.take(NAMES).collect();
    let more = format!("{} more", saved.changed.len().saturating_sub(NAMES));
    if saved.changed.len() > NAMES {
        told.push(&more);
    }
    let since = format!("its saved result is from revision {}", saved.revision);
    match told.is_empty() {
        true => format!("{since}, and what changed since then was not kept"),
        false => format!("{since}{SINCE}{}", told.join(", ")),
    }
}

/// What `told` named in this reason, for the plain text of `details`.
pub(super) fn cause(reason: &str) -> Option<&str> {
    let (_, names) = reason.split_once(SINCE)?;
    names.split("; its last run").next()
}

fn strings(of: &Value) -> impl Iterator<Item = String> + '_ {
    list(of).iter().map(|p| s(p).to_owned())
}
