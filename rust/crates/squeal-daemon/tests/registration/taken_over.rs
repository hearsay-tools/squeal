//! 032-649. Another worktree of the clone has run exactly the state that this
//! one gets now. This one has an older result of its own for the test.
use super::fixture::*;
use crate::common::git;
use squeal_daemon::{
    registration::{Handle, Owners},
    socket::Settings,
};
use squeal_engine::outcomes::{Known, Outcome};
use squeal_store::layout::worktree_id_of_real_path;
use std::{
    fs,
    path::{Path, PathBuf},
};

const PASS: &str = "import test from 'node:test';test('works',()=>{});";
const FAIL: &str = "import test from 'node:test';test('works',()=>{throw Error('red')});";
const SLOW: &str =
    "import test from 'node:test';test('works',()=>new Promise(r=>setTimeout(r,1500)));";
const HANGS: &str =
    "import test from 'node:test';test('works',()=>new Promise(r=>setTimeout(r,20000)));";

fn id(root: &Path) -> String {
    worktree_id_of_real_path(root.to_str().unwrap())
}

/// The key of the one test file, once its result is current at another one.
fn moved(h: &Handle, from: Option<&str>) -> String {
    let mut key = None;
    wait(|| {
        let files = h.status(true, end()).unwrap().detail.unwrap().files;
        key = files
            .into_iter()
            .find(|f| f.current && !f.looks_again && Some(f.key.as_str()) != from)
            .map(|f| f.key);
        key.is_some()
    });
    key.unwrap()
}

/// `peer` has a result of its own for the first state, and `first` has
/// `peer`'s.
struct Two {
    repo: Repo,
    peer: PathBuf,
    _pool: Owners,
    first: Handle,
    second: Handle,
    before: String,
}

impl Two {
    fn new(old: &str) -> Self {
        Self::with(old, |_| {}, |_| {})
    }

    fn with(old: &str, tree: impl Fn(&Path), other: impl Fn(&mut Settings)) -> Self {
        let repo = Repo::live(old, true);
        let peer = repo.linked();
        tree(&repo.root);
        tree(&peer);
        let (pool, _) = single_slot(&repo);
        let mut s = settings(&peer);
        other(&mut s);
        let second = pool.start(s).unwrap();
        let before = moved(&second, None);
        let first = pool.start(settings(&repo.root)).unwrap();
        moved(&first, None);
        let two = Self {
            repo,
            peer,
            _pool: pool,
            first,
            second,
            before,
        };
        // A new failure ran once more.
        let ran = 1 + i64::from(old == FAIL);
        assert_eq!(two.runs(), ran, "a result of its own");
        two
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

    /// Another text, also where the outcome stays.
    fn write(root: &Path, test: &str) {
        fs::write(root.join("x.test.mjs"), format!("{test}\n// changed")).unwrap();
    }

    /// What the second worktree has after one more listing.
    fn known(&self) -> Known {
        let mut d = self.second.refresh(true, end()).unwrap().detail.unwrap();
        assert!(d.files[0].current);
        d.files.remove(0).known.unwrap()
    }

    fn end(self) {
        for h in [self.second, self.first] {
            assert!(!h.retire(end()).unwrap().failed);
        }
    }
}

/// How many runs the second worktree needs for the change, whose result it
/// has then, and its news of it.
fn same_change(old: &str, new: &str, merge: bool) -> (i64, &'static str, Vec<String>) {
    let two = Two::new(old);
    let (root, peer) = (&two.repo.root, &two.peer);
    let (news, before) = (two.news().len(), two.runs());
    Two::write(root, new);
    let after = moved(&two.first, Some(&two.before));
    if merge {
        git(root, &["commit", "-qam", "change"]);
        git(root, &["branch", "changed"]);
        git(peer, &["merge", "-q", "--ff-only", "changed"]);
    } else {
        Two::write(peer, new);
    }
    assert_eq!(moved(&two.second, Some(&two.before)), after);
    let known = two.known();
    // Another listing has nothing to add.
    fs::write(peer.join("later.mjs"), "").unwrap();
    assert_eq!(two.known(), known);
    let from = if known.run.worktree == id(peer) {
        "own"
    } else {
        assert_eq!(known.run.worktree, id(root));
        "first"
    };
    let told = two.news().split_off(news);
    let ran = two.runs() - before;
    two.end();
    (ran, from, told)
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_pass_of_another_worktree_stands_where_an_older_own_result_was() {
    for merge in [false, true] {
        let (ran, from, kinds) = same_change(PASS, PASS, merge);
        assert_eq!((ran, from), (0, "first"), "merge {merge}");
        assert!(kinds.is_empty(), "{kinds:?}");
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_fix_of_another_worktree_is_news_once_without_a_run() {
    for merge in [false, true] {
        let (ran, from, kinds) = same_change(FAIL, PASS, merge);
        assert_eq!((ran, from), (0, "first"), "merge {merge}");
        assert_eq!(kinds, ["fail-to-pass"]);
    }
}

/// 001-170: a failure of another worktree is confirmed by a run here.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_of_another_worktree_runs_here_before_it_is_news() {
    for merge in [false, true] {
        let (ran, from, kinds) = same_change(PASS, FAIL, merge);
        assert!(ran > 0, "merge {merge}");
        assert_eq!(from, "own");
        assert_eq!(kinds, ["pass-to-fail"]);
    }
}

/// Both have run the state, one after the other.
#[test]
#[ignore = "requires paired Node executables"]
fn an_own_result_at_the_present_key_stays_beside_an_older_and_a_newer_one() {
    let two = Two::new(PASS);
    let (root, peer) = (two.repo.root.clone(), two.peer.clone());
    let both = [(&two.first, &root), (&two.second, &peer)];
    // Queued in both before the first run can end.
    for (h, root) in both {
        Two::write(root, SLOW);
        h.refresh(false, end()).unwrap();
    }
    let known = |h: &Handle| {
        let mut d = h.refresh(true, end()).unwrap().detail.unwrap();
        d.files.remove(0).known.unwrap()
    };
    let [one, other] = both.map(|(h, root)| {
        moved(h, Some(&two.before));
        let k = known(h);
        assert_eq!(k.run.worktree, id(root));
        k
    });
    assert_eq!(one.key, other.key);
    assert_ne!(one.recorded_at, other.recorded_at);
    for name in ["a.mjs", "b.mjs"] {
        for ((h, root), own) in both.iter().zip([&one, &other]) {
            fs::write(root.join(name), "").unwrap();
            assert_eq!(&known(h), own);
        }
    }
    assert_eq!(two.runs(), 2);
    assert!(two.news().is_empty());
    two.end();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_result_of_another_environment_is_not_taken_over() {
    let config = |root: &Path, change: &dyn Fn(String) -> String| {
        let path = root.join("squeal.config.json");
        let text = change(fs::read_to_string(&path).unwrap());
        fs::write(path, text).unwrap();
    };
    let allow = r#"{"env":{"allowlist":["FLAVOR"]},"#;
    let test = format!("import 'a';{PASS}");
    for case in ["variable", "node", "install"] {
        let two = Two::with(
            &test,
            |root| {
                config(root, &|c| c.replacen('{', allow, 1));
                if root.ends_with("peer") && case == "node" {
                    let node = |name| std::env::var(name).unwrap();
                    let (from, to) = (node("SQUEAL_PEER_NODE"), node("SQUEAL_NODE"));
                    assert_ne!(from, to);
                    config(root, &|c| c.replace(&from, &to));
                }
                let other = root.ends_with("peer") && case == "install";
                let dir = root.join("node_modules/a");
                fs::create_dir(&dir).unwrap();
                fs::write(dir.join("index.js"), "").unwrap();
                let version = if other { "1.0.0" } else { "2.0.0" };
                let package = format!(r#"{{"name":"a","version":"{version}"}}"#);
                fs::write(dir.join("package.json"), &package).unwrap();
                let lock = format!(r#"{{"packages":{{"node_modules/a":{package}}}}}"#);
                fs::write(root.join("node_modules/.package-lock.json"), lock).unwrap();
            },
            |s| {
                if case == "variable" {
                    s.env.insert("FLAVOR".into(), "other".into());
                }
            },
        );
        let older = moved(&two.first, None);
        assert_ne!(older, two.before, "{case}");
        for root in [&two.repo.root, &two.peer] {
            Two::write(root, &test);
        }
        let there = moved(&two.first, Some(&older));
        let here = moved(&two.second, Some(&two.before));
        assert_ne!(there, here, "{case}");
        assert_eq!(two.known().run.worktree, id(&two.peer), "{case}");
        assert_eq!(two.runs(), 2, "{case}");
        two.end();
    }
}

/// The run ended without a verdict of the test.
#[test]
#[ignore = "requires paired Node executables"]
fn an_unfinished_run_of_another_worktree_is_not_taken_over() {
    let limit = |root: &Path| {
        let path = root.join("squeal.config.json");
        let text = fs::read_to_string(&path).unwrap();
        let limit = r#"{"runner":{"timeoutMs":1500},"#;
        fs::write(path, text.replacen('{', limit, 1)).unwrap();
    };
    let two = Two::with(PASS, limit, |_| {});
    Two::write(&two.repo.root, HANGS);
    let ended = |h: &Handle, root: &Path| {
        wait(|| {
            let mut d = h.refresh(true, end()).unwrap().detail.unwrap();
            let k = d.files.remove(0).known;
            k.is_some_and(|k| {
                k.run.worktree == id(root) && k.states.iter().any(|s| s.outcome == Outcome::Unknown)
            })
        });
    };
    ended(&two.first, &two.repo.root);
    Two::write(&two.peer, HANGS);
    ended(&two.second, &two.peer);
    assert!(two.runs() > 1);
    two.end();
}

/// Its worktree is deleted, its result is still that of this state.
#[test]
#[ignore = "requires paired Node executables"]
fn a_result_of_a_deleted_worktree_stands_until_its_rows_go() {
    let repo = Repo::live(PASS, true);
    let peer = repo.linked();
    let gone = repo.root.parent().unwrap().join("gone");
    let git = |args: &[&str]| git(&repo.root, args);
    git(&["worktree", "add", "-q", "--detach", "../gone"]);
    fs::create_dir(gone.join("node_modules")).unwrap();
    let (pool, _) = single_slot(&repo);
    let second = pool.start(settings(&peer)).unwrap();
    let before = moved(&second, None);
    let first = pool.start(settings(&gone)).unwrap();
    moved(&first, None);
    Two::write(&gone, PASS);
    let after = moved(&first, Some(&before));
    assert!(!first.retire(end()).unwrap().failed);
    git(&["worktree", "remove", "--force", "../gone"]);
    Two::write(&peer, PASS);
    assert_eq!(moved(&second, Some(&before)), after);
    let mut d = second.refresh(true, end()).unwrap().detail.unwrap();
    assert_eq!(d.files.remove(0).known.unwrap().run.worktree, id(&gone));
    assert!(!second.retire(end()).unwrap().failed);
}

/// A clean-up took rows of the other worktree's set, the failed one among
/// them. Its witness still knows them.
#[test]
#[ignore = "requires paired Node executables"]
fn a_cut_set_of_another_worktree_does_not_hide_its_failure() {
    let two = Two::new(PASS);
    Two::write(&two.repo.root, FAIL);
    let after = moved(&two.first, Some(&two.before));
    let sql = "DELETE FROM results WHERE key=? AND outcome='fail'";
    assert_eq!(two.repo.fault_db().execute(sql, [&after]).unwrap(), 1);
    Two::write(&two.peer, FAIL);
    assert_eq!(moved(&two.second, Some(&two.before)), after);
    let known = two.known();
    assert!(known.states.iter().any(|s| s.outcome == Outcome::Fail));
    assert_eq!((known.run.worktree, two.runs()), (id(&two.peer), 3));
    two.end();
}
