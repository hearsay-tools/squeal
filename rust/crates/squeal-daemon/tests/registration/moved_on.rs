//! 032-657. Another worktree has run the state that this one gets now, and
//! has moved on since. Its witness is of its last run, so only the rows at the
//! key still tell of the earlier one.
use super::fixture::*;
use crate::common::git;
use squeal_daemon::{
    registration::{Handle, Owners},
    results,
};
use squeal_engine::outcomes::{Known, Outcome};
use squeal_store::layout::worktree_id_of_real_path;
use std::{
    fs,
    path::{Path, PathBuf},
};

const PASS: &str = "import test from 'node:test';test('works',()=>{});test('other',()=>{});";
const FAIL: &str =
    "import test from 'node:test';test('works',()=>{throw Error('red')});test('other',()=>{});";

fn id(root: &Path) -> String {
    worktree_id_of_real_path(root.to_str().unwrap())
}

fn write(root: &Path, test: &str, mark: &str) {
    fs::write(root.join("x.test.mjs"), format!("{test}\n// {mark}")).unwrap();
}

/// The present key and its result, once that is another one than `from`.
fn current(h: &Handle, from: Option<&Known>) -> Known {
    let mut known = None;
    wait(|| {
        let mut d = h.refresh(true, end()).unwrap().detail.unwrap();
        let Some(f) = d.files.pop() else { return false };
        known = f.known.filter(|k| {
            f.current && k.key.as_ref() == Some(&f.key) && from.is_none_or(|o| o.key != k.key)
        });
        known.is_some()
    });
    known.unwrap()
}

/// `first` ran the shared state and then another one. `second` has a result
/// of its own for an older state.
struct Moved {
    repo: Repo,
    peer: PathBuf,
    _pool: Owners,
    first: Handle,
    second: Handle,
    shared: Known,
    old: Known,
}

impl Moved {
    fn new(old: &str, shared: &str) -> Self {
        let repo = Repo::live(old, true);
        let peer = repo.linked();
        let (pool, _) = single_slot(&repo);
        let second = pool.start(settings(&peer)).unwrap();
        let old = current(&second, None);
        let first = pool.start(settings(&repo.root)).unwrap();
        current(&first, None);
        write(&repo.root, shared, "shared");
        let shared = current(&first, Some(&old));
        assert_eq!(shared.run.worktree, id(&repo.root));
        write(&repo.root, PASS, "moved on");
        let last = current(&first, Some(&shared));
        assert_eq!(last.run.worktree, id(&repo.root));
        Self {
            repo,
            peer,
            _pool: pool,
            first,
            second,
            shared,
            old,
        }
    }

    fn sql(&self, sql: &str) {
        let n = self.repo.fault_db().execute(sql, []).unwrap();
        assert!(n > 0, "{sql}");
    }

    /// The runs of the second worktree.
    fn runs(&self) -> i64 {
        let sql = "SELECT count(*) FROM runs WHERE worktree_id=?";
        self.repo
            .read(|tx| tx.query_row(sql, [id(&self.peer)], |r| r.get(0)))
    }

    fn news(&self) -> Vec<String> {
        self.repo.read(|tx| {
            tx.prepare(
                "SELECT t.kind FROM transitions t JOIN checks c ON c.id=t.check_id
                 WHERE t.worktree_id=? AND c.kind='test' ORDER BY t.id",
            )?
            .query_map([id(&self.peer)], |r| r.get(0))?
            .collect()
        })
    }

    /// What the second worktree has at the shared state.
    fn follow(&self, test: &str) -> Known {
        write(&self.peer, test, "shared");
        let known = current(&self.second, Some(&self.old));
        assert_eq!(known.key, self.shared.key);
        known
    }

    /// It needs a run of its own.
    fn runs_here(self, test: &str, why: &str) -> Known {
        let before = self.runs();
        let known = self.follow(test);
        assert_eq!(known.run.worktree, id(&self.peer), "{why}");
        assert!(self.runs() > before, "{why}");
        self.end();
        known
    }

    fn end(self) {
        for h in [self.second, self.first] {
            assert!(!h.retire(end()).unwrap().failed);
        }
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_pass_stands_though_its_worktree_has_moved_on() {
    for (old, kinds) in [(PASS, &[][..]), (FAIL, &["fail-to-pass"])] {
        let m = Moved::new(old, PASS);
        let (before, told) = (m.runs(), m.news().len());
        let known = m.follow(PASS);
        assert_eq!(known.run, m.shared.run);
        // Another listing has nothing to add.
        fs::write(m.peer.join("later.mjs"), "").unwrap();
        assert_eq!(current(&m.second, None), known);
        assert_eq!(m.runs(), before);
        assert_eq!(m.news().split_off(told), kinds);
        // This worktree has a witness for it now.
        let stored = m.repo.read(|tx| results::load(tx, &id(&m.peer)));
        assert_eq!(stored[0].1.run, known.run);
        m.end();
    }
}

/// `git merge` brings the state, and a new worktree starts with it.
#[test]
#[ignore = "requires paired Node executables"]
fn a_new_worktree_and_a_merge_take_it_too() {
    let repo = Repo::live(PASS, true);
    let (pool, _) = single_slot(&repo);
    let first = pool.start(settings(&repo.root)).unwrap();
    let shared = current(&first, None);
    write(&repo.root, PASS, "moved on");
    let last = current(&first, Some(&shared));
    git(&repo.root, &["branch", "next"]);
    let peer = repo.linked();
    let second = pool.start(settings(&peer)).unwrap();
    assert_eq!(current(&second, None).run, shared.run);
    git(&repo.root, &["commit", "-qam", "next"]);
    git(&repo.root, &["branch", "-f", "next"]);
    write(&repo.root, PASS, "and again");
    current(&first, Some(&last));
    git(&peer, &["merge", "-q", "--ff-only", "next"]);
    assert_eq!(current(&second, Some(&shared)).run, last.run);
    let sql = "SELECT count(*) FROM runs WHERE worktree_id=?";
    let ran: i64 = repo.read(|tx| tx.query_row(sql, [id(&peer)], |r| r.get(0)));
    assert_eq!(ran, 0);
    for h in [second, first] {
        assert!(!h.retire(end()).unwrap().failed);
    }
}

/// 001-170: a failure elsewhere is no evidence here.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_runs_here() {
    let known = Moved::new(PASS, FAIL).runs_here(FAIL, "failure");
    assert!(known.states.iter().any(|s| s.outcome == Outcome::Fail));
}

/// `K` is the shared key, `P` the first worktree.
fn damaged(sqls: &[&str], shared: &str, why: &str) {
    let m = Moved::new(PASS, shared);
    for sql in sqls {
        let key = m.shared.key.as_ref().unwrap();
        m.sql(&sql.replace("'K'", &format!("'{key}'")));
    }
    let known = m.runs_here(shared, why);
    let failed = known.states.iter().any(|s| s.outcome == Outcome::Fail);
    assert_eq!(failed, shared == FAIL, "{why}");
}

const LAST: &str = "UPDATE results SET rowid=(SELECT max(rowid)+1 FROM results) WHERE key='K'
    AND check_id IN (SELECT id FROM checks WHERE kind='file')";

/// The clean-up of a TypeScript daemon deletes the first rows first.
#[test]
#[ignore = "requires paired Node executables"]
fn a_set_with_a_check_missing_runs_here() {
    let first = "DELETE FROM results WHERE rowid=(SELECT min(rowid) FROM results WHERE key='K')";
    let failed = "DELETE FROM results WHERE key='K' AND outcome='fail' AND check_id IN
        (SELECT id FROM checks WHERE kind='test')";
    let file = "UPDATE results SET outcome='pass' WHERE key='K'";
    damaged(&[first], PASS, "without the file's row");
    // What a set of the TypeScript daemon is when its failure is gone.
    damaged(&[LAST, failed, file], FAIL, "without its failure");
}

/// Its rows look alike, but it is none that says that a set is whole.
#[test]
#[ignore = "requires paired Node executables"]
fn a_set_of_another_writer_runs_here() {
    damaged(&[LAST], PASS, "TypeScript, and betas up to 81");
    let import = "UPDATE results SET worktree_id='import:x',run_id='import:x',revision=0
        WHERE key='K'";
    damaged(&[import], PASS, "CI import");
    let mixed = "UPDATE results SET run_id='other' WHERE key='K' AND check_id=
        (SELECT max(check_id) FROM results WHERE key='K')";
    damaged(&[mixed], PASS, "two runs");
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_set_whose_run_was_refused_runs_here() {
    const RUN: &str = "WHERE id=(SELECT run_id FROM results WHERE key='K' LIMIT 1)";
    for (change, why) in [
        ("UPDATE runs SET end_state='crashed'", "crashed"),
        ("UPDATE runs SET end_state='timed-out'", "timed out"),
        ("UPDATE runs SET end_state=NULL,ended_at=NULL", "not ended"),
        ("UPDATE runs SET test_files='[]'", "not of this file"),
        ("UPDATE runs SET worktree_id='other'", "of another worktree"),
        ("DELETE FROM runs", "unknown"),
    ] {
        damaged(&[&format!("{change} {RUN}")], PASS, why);
    }
}
