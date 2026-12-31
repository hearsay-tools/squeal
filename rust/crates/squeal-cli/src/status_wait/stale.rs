//! Why a saved result is none of the files as they are now: which of the test's
//! inputs changed since (032-1266). The answer names inputs, never their values.
use super::*;
use rusqlite::OptionalExtension;
use squeal_keys::files::{GIT_COMMIT_PATH, GIT_CONFIG_PATH, GIT_HEAD_PATH};
use squeal_states::model::KeyRow;
use squeal_store::Snapshot;
use std::collections::BTreeSet;

/// A broad edit leaves many files stale, for the same reason.
const FILES: usize = 50;
const NAMES: usize = 3;

pub(super) fn explain(store: &Store, mut answer: Answer) -> Answer {
    let files = answer.selected.files.iter_mut();
    let mut stale: Vec<_> = files.filter(|f| f.state == Validity::Stale).collect();
    if !stale.is_empty() {
        // Without an answer, the text says less.
        let _ = store.now(|db| {
            for f in stale.iter_mut().take(FILES) {
                f.why = why(db, &store.id, &f.row).map_err(|e| db.error(e))?;
            }
            Ok(())
        });
    }
    answer
}

fn why(db: &Snapshot<'_>, wt: &str, row: &KeyRow) -> rusqlite::Result<Option<String>> {
    let (conn, file) = (db.connection(), &row.test_file);
    // The last result of this worktree, and the inputs as the clone last knew them.
    let last: Option<(i64, i64, String)> = conn
        .query_row(
            "SELECT max(r.recorded_at),r.revision,t.closure_paths FROM checks c
             JOIN results r ON r.worktree_id=?1 AND r.check_id=c.id
             JOIN test_files t ON t.project=c.project AND t.path=c.test_path
             WHERE c.project=?2 AND c.test_path=?3 AND c.kind IN ('test','file')
             GROUP BY t.path",
            (wt, &file.project, &file.path),
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let Some((at, revision, list)) = last else {
        return Ok(None);
    };
    let mut inputs: BTreeSet<_> = names(&list).into_iter().collect();
    inputs.insert(file.path.clone());
    let mut changed = BTreeSet::new();
    let moves = db.meta(&format!("{}{wt}", squeal_store::GIT_MOVES));
    let moves = moves
        .ok()
        .flatten()
        .and_then(|raw| squeal_json::parse(&raw).ok());
    for (name, words) in [
        (GIT_CONFIG_PATH, "the Git settings of the repository"),
        (GIT_HEAD_PATH, "the checked-out branch"),
        (GIT_COMMIT_PATH, "the commit of the branch"),
    ] {
        let moved = moves.as_ref().and_then(|m| m[name].as_i64());
        if inputs.contains(name) && moved.is_some_and(|moved| moved >= at) {
            changed.insert((0, words.to_owned()));
        }
    }
    let mut later = conn.prepare(
        "SELECT changes FROM revisions WHERE worktree_id=?1 AND created_at>?2 AND trigger<>'start'",
    )?;
    let mut later = later.query((wt, at))?;
    while let Some(row) = later.next()? {
        let raw: String = row.get(0)?;
        let of = squeal_json::parse(&raw).unwrap_or(Value::Null);
        let paths = list_of(&of).filter(|p| inputs.contains(p));
        changed.extend(paths.map(|p| (1, p)));
    }
    let mut told: Vec<_> = changed
        .iter()
        .take(NAMES)
        .map(|(_, name)| &**name)
        .collect();
    let more = format!("{} more", changed.len().saturating_sub(NAMES));
    if changed.len() > NAMES {
        told.push(&more);
    }
    let since = format!("its saved result is from revision {revision}");
    Ok(Some(match told.is_empty() {
        true => format!("{since}, and what changed since then was not kept"),
        false => format!("{since}; changed since then: {}", told.join(", ")),
    }))
}
fn names(raw: &str) -> Vec<String> {
    let paths = squeal_json::parse(raw).unwrap_or(Value::Null);
    list(&paths).iter().map(|p| s(p).to_owned()).collect()
}
fn list_of(changes: &Value) -> impl Iterator<Item = String> + '_ {
    list(changes).iter().map(|c| s(&c["path"]).to_owned())
}
