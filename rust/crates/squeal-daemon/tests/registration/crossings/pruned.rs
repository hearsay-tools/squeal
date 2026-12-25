//! 032-655 and 657 beside the clean-up of a stable daemon. It keeps the newest
//! result of the main worktree for each check, not for each set: what stays of
//! an earlier set can be its file and the tests that passed.
use super::*;
use squeal_engine::outcomes::Check;

/// The tests of the only file, by name, and whether each fails.
fn tests(root: &Path, runner: Runner, all: &[(&str, bool)]) {
    let mut text = String::from(match runner {
        Node => "import test from 'node:test';",
        Vitest => "import {test} from 'vitest';",
    });
    for (name, red) in all {
        let body = if *red { "throw Error('red')" } else { "" };
        text += &format!("test('{name}',()=>{{{body}}});");
    }
    fs::write(root.join(test(0)), text).unwrap();
}

fn kept(repo: &Repo, known: &Known) -> Vec<String> {
    let sql = "SELECT c.kind||c.full_name FROM results r JOIN checks c ON c.id=r.check_id
        WHERE r.key=? ORDER BY 1";
    repo.read(|tx| {
        tx.prepare(sql)?
            .query_map([&known.key], |r| r.get(0))?
            .collect()
    })
}

/// `squeal run --force` in a worktree without a daemon.
fn forced(repo: &Repo, root: &Path) {
    let mut j = repo.at(root, "forced");
    drive(&mut j, |j| {
        let files = j.engine().status().files;
        j.engine().control().ready && files.len() == 1 && files[0].current
    });
    let file = j.engine().status().files.remove(0).file;
    j.engine_mut().request_live_forced(&[file]).unwrap();
    drive(&mut j, |j| {
        let known = j.engine().status().files.remove(0).known;
        known.is_some_and(|k| k.run.worktree == id(root)) && j.engine().pending().is_none()
    });
    j.retire().unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_set_that_lost_its_failure_to_the_clean_up_is_no_result() {
    for runner in [Node, Vitest] {
        let (repo, peer) = clone(runner, 1);
        let root = &repo.root;
        let red = [("one", false), ("two", true)];
        tests(root, runner, &red);
        let pool = pool(&repo);
        let first = pool.start(settings(root)).unwrap();
        let old = settled(&first, &[0]).remove(&test(0)).unwrap();
        tests(root, runner, &[("one", false), ("two", false)]);
        settled(&first, &[]);
        tests(root, runner, &red[..1]);
        settled(&first, &[]);
        // A whole set is good again.
        tests(root, runner, &red);
        let again = settled(&first, &[0]).remove(&test(0)).unwrap();
        assert_eq!(again.run, old.run, "{runner:?}");
        repo.reader("registration/crossings/prune.mjs", &["8"]);

        tests(&peer, runner, &red[..1]);
        forced(&repo, &peer);
        tests(root, runner, &red[..1]);
        settled(&first, &[]);
        repo.reader("registration/crossings/prune.mjs", &["8"]);
        assert_eq!(kept(&repo, &old), ["file", "testone"], "{runner:?}");

        tests(root, runner, &red);
        let known = settled(&first, &[0]).remove(&test(0)).unwrap();
        assert_eq!(known.key, old.key);
        assert_ne!(known.run, old.run, "{runner:?}");
        let two = |k: &Known| {
            let named = |c: &Check| matches!(c, Check::Test(n) if n.to_string_lossy() == "two");
            k.states
                .iter()
                .any(|s| named(&s.check) && s.outcome == Outcome::Fail)
        };
        assert!(two(&known), "{runner:?}");
        retire(first);
    }
}
