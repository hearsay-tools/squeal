//! 032-649. Another worktree of the clone has run exactly the state that this
//! one gets now. This one has an older result of its own for the test.
use super::fixture::*;
use crate::common::git;
use squeal_daemon::registration::Handle;
use squeal_store::layout::worktree_id_of_real_path;
use std::{fs, path::Path};

const PASS: &str = "import test from 'node:test';test('works',()=>{});";
const FAIL: &str = "import test from 'node:test';test('works',()=>{throw Error('red')});";

fn id(root: &Path) -> String {
    worktree_id_of_real_path(root.to_str().unwrap())
}

fn runs(repo: &Repo, root: &Path) -> i64 {
    let sql = "SELECT count(*) FROM runs WHERE worktree_id=?";
    repo.read(|tx| tx.query_row(sql, [id(root)], |r| r.get(0)))
}

/// The key of the one test file, once its result is current at another one.
fn moved(h: &Handle, from: Option<&str>) -> String {
    let mut key = None;
    wait(|| {
        let files = h.status(true, end()).unwrap().detail.unwrap().files;
        key = files
            .into_iter()
            .find(|f| f.current && Some(f.key.as_str()) != from)
            .map(|f| f.key);
        key.is_some()
    });
    key.unwrap()
}

/// How many runs the second worktree needs for the change, whose result it
/// has then, and its transitions.
fn same_change(old: &str, new: &str, merge: bool) -> (i64, String, Vec<String>) {
    let repo = Repo::live(old, true);
    let peer = repo.linked();
    let (pool, _) = single_slot(&repo);
    let second = pool.start(settings(&peer)).unwrap();
    let before = moved(&second, None);
    assert_eq!(runs(&repo, &peer), 1, "a result of its own");
    let first = pool.start(settings(&repo.root)).unwrap();
    assert_eq!(moved(&first, None), before);

    // Another text, also where the outcome stays.
    let new = format!("{new}\n// changed");
    fs::write(repo.root.join("x.test.mjs"), &new).unwrap();
    let after = moved(&first, Some(&before));
    if merge {
        git(&repo.root, &["commit", "-qam", "change"]);
        git(&repo.root, &["branch", "changed"]);
        git(&peer, &["merge", "-q", "--ff-only", "changed"]);
    } else {
        fs::write(peer.join("x.test.mjs"), &new).unwrap();
    }
    assert_eq!(moved(&second, Some(&before)), after);
    let files = second.refresh(true, end()).unwrap().detail.unwrap().files;
    let from = files[0].known.as_ref().unwrap().run.worktree.clone();
    let from = if from == id(&peer) { "own" } else { "first" };
    let kinds = repo.read(|tx| {
        tx.prepare(
            "SELECT t.kind FROM transitions t JOIN checks c ON c.id=t.check_id
             WHERE t.worktree_id=? AND c.kind='test' ORDER BY t.at",
        )?
        .query_map([id(&peer)], |r| r.get(0))?
        .collect()
    });
    let ran = runs(&repo, &peer) - 1;
    for h in [second, first] {
        assert!(!h.retire(end()).unwrap().failed);
    }
    (ran, from.into(), kinds)
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_pass_of_another_worktree_stands_where_an_older_own_result_was() {
    for merge in [false, true] {
        let (ran, from, kinds) = same_change(PASS, PASS, merge);
        assert_eq!((ran, from.as_str()), (0, "first"), "merge {merge}");
        assert!(kinds.is_empty(), "{kinds:?}");
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_fix_of_another_worktree_is_told_once_without_a_run() {
    for merge in [false, true] {
        let (ran, from, kinds) = same_change(FAIL, PASS, merge);
        assert_eq!((ran, from.as_str()), (0, "first"), "merge {merge}");
        assert_eq!(kinds, ["fail-to-pass"]);
    }
}

/// 001-170: a failure of another worktree is confirmed by a run here.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_of_another_worktree_runs_here_before_it_is_told() {
    for merge in [false, true] {
        let (ran, from, kinds) = same_change(PASS, FAIL, merge);
        assert!(ran > 0, "merge {merge}");
        assert_eq!(from, "own");
        assert_eq!(kinds, ["pass-to-fail"]);
    }
}
