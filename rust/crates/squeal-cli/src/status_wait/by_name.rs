//! 032-1362: the answer of an engine that lists an edit's own tests before the
//! rest. It says of the named test files alone that their results are current.
use super::*;

/// More names than this wait for the whole list, as a tier holds no more tests.
const MOST: usize = 50;

/// The names that such an answer can be asked for: files of this worktree.
pub(super) fn names(store: &Store) -> Vec<String> {
    let inside = |p: &str| !p.split('/').any(|part| matches!(part, "" | "." | ".."));
    let mut files = store.names.iter();
    if store.names.len() > MOST || !files.all(|(p, dir)| !dir && inside(p)) {
        return vec![];
    }
    store.names.iter().map(|(p, _)| p.clone()).collect()
}

/// Whether the answer covers each selected file as the store has it: every
/// project that has one of the names, at this key and with this verdict.
pub(super) fn proves(obs: &Value, selected: &Selection) -> bool {
    let named = list(&obs["named"]);
    let same = |f: &selection::File| {
        let file = &f.row.test_file;
        let own = named
            .iter()
            .find(|n| n["project"] == file.project.as_str() && n["path"] == file.path.as_str());
        own.is_some_and(|n| {
            let failed = self::n(&n["known"]["fail"]) > 0;
            yes(&n["current"])
                && f.named
                && !f.told
                && f.state == Validity::Current
                && f.row.key.is_some()
                && n["key"].as_str() == f.row.key.as_deref()
                && failed == (f.verdict == Some("fail"))
        })
    };
    !named.is_empty()
        && !yes(&obs["ready"])
        && !yes(&obs["held"])
        && !yes(&obs["problem"])
        && selected.unseen.is_empty()
        && selected.unmatched.is_empty()
        && selected.unanswered.is_empty()
        && selected.not_run.is_empty()
        && !selected.files.is_empty()
        && selected.files.iter().all(same)
}

/// Whether that still holds after the store was read. An edit that came meanwhile
/// is caught as in any other look: by the disk for the named files, and for what
/// they read by the daemon, which has taken note of it or has not yet heard of it.
/// Its last word is at hand, so this waits for no step of the engine.
pub(super) fn stands(
    (live, by): (&Live, Instant),
    (obs, status): (&Value, &Value),
    (store, cut): (&Store, &Selection),
) -> bool {
    let same = |now: Value| {
        let same = ["revision", "withdrawals", "conflict", "problem"];
        same.iter().all(|k| now[*k] == obs[*k])
    };
    obs["revision"] == status["revision"]
        && store.moved_on(cut, status) == Some(false)
        && live.status(false, by).is_ok_and(same)
}
