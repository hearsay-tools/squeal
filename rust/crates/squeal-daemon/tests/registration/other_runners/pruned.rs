//! 655 and 764 beside 736: a result of these runners whose run or rows the
//! clean-up of a stable daemon took is no result, here and in a second worktree.
use super::*;
use crate::engine::journal::drive;

fn prune(two: &Two) {
    let days = &["8"];
    two.repo.reader("registration/crossings/prune.mjs", days);
}

fn on_record(two: &Two, k: &Known) -> bool {
    two.repo.read(|tx| {
        tx.prepare("SELECT 1 FROM runs WHERE id=?")?
            .exists([&k.run.run_id])
    })
}

/// What became of the tests in this worktree.
fn news(two: &Two, root: &Path) -> Vec<String> {
    let sql = "SELECT t.kind FROM transitions t JOIN checks c ON c.id=t.check_id
        WHERE t.worktree_id=? AND c.kind='test' ORDER BY t.id";
    two.repo.read(|tx| {
        tx.prepare(sql)?
            .query_map([id(root)], |r| r.get(0))?
            .collect()
    })
}

/// `squeal run --force` in a worktree without a daemon.
fn forced(two: &Two, root: &Path) {
    let bin = two.bin();
    let path = |v: &mut std::collections::BTreeMap<_, _>| {
        v.insert("PATH".into(), bin.into());
    };
    let registration = two.repo.registration_with(root, "forced", path);
    let (scratch, writer) = (&two.repo.scratch, &two.repo.writer);
    let mut j =
        squeal_daemon::journal::Journal::start(scratch, writer, registration, 0, 100).unwrap();
    drive(&mut j, |j| {
        let files = j.engine().status().files;
        j.engine().control().ready && files.len() == 1 && files[0].current
    });
    let old = j.engine().status().files.remove(0);
    let run = old.known.unwrap().run;
    j.engine_mut().request_live_forced(&[old.file]).unwrap();
    drive(&mut j, |j| {
        let known = j.engine().status().files.remove(0).known;
        known.is_some_and(|k| k.run != run) && j.engine().pending().is_none()
    });
    j.retire().unwrap();
}

/// 032-764. The rows at the key are of a later run elsewhere, so the clean-up
/// takes the run of what this worktree shows. A pass was taken over (736), a
/// failure is its own. Either runs here without a restart, and is no news.
fn lost(runner: Runner, red: bool, start: &str) {
    let case = format!("{runner:?} {red} {start}");
    let two = Two::new(runner, if red { fail(runner) } else { pass(runner) });
    let (main, peer) = (&two.repo.root, &two.peer);
    let (root, other) = if red { (main, peer) } else { (peer, main) };
    let first = two.start(main);
    let old = current(&first, None);
    assert_eq!(failed(&old), red, "{case}");
    let h = if red {
        let second = two.start(other);
        assert_ne!(current(&second, None).run, old.run, "{case}");
        end_all([second]);
        first
    } else {
        end_all([first]);
        let config = root.join("squeal.config.json");
        let text = fs::read_to_string(&config).unwrap();
        fs::write(&config, text.replace("lookup-then-run-missing", start)).unwrap();
        let h = two.start(root);
        assert_eq!(current(&h, None).run, old.run, "{case}");
        forced(&two, other);
        h
    };
    assert!(on_record(&two, &old), "{case}");
    prune(&two);
    assert!(!on_record(&two, &old), "{case}");

    let mut here = None;
    wait(|| {
        let _ = h.refresh(true, end());
        let known = current(&h, None);
        let done = on_record(&two, &known);
        here = Some(known);
        done
    });
    let here = here.unwrap();
    assert_eq!((&here.key, failed(&here)), (&old.key, red), "{case}");
    assert_eq!(here.run.worktree, id(root), "{case}");
    // The clean-up also took the first run of a worktree that had its own.
    assert_eq!(two.runs(root), 1, "{case}");
    let told = news(&two, root);
    assert_eq!(told.len(), usize::from(red), "{case} {told:?}");
    two.write(root, if red { pass(runner) } else { fail(runner) });
    let next = current(&h, Some(&here));
    assert_eq!(failed(&next), !red, "{case}");
    assert_eq!(news(&two, root).len(), told.len() + 1, "{case}");
    end_all([h]);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_pass_that_was_taken_over_runs_here_once_the_clean_up_took_its_run() {
    lost(Pytest, false, "lookup-then-run-missing");
    lost(Pytest, false, "lookup-only");
    lost(PytestInContainer, false, "lookup-then-run-missing");
    lost(NodeInContainer, false, "lookup-then-run-missing");
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_own_failure_runs_again_once_the_clean_up_took_its_run() {
    lost(Pytest, true, "lookup-then-run-missing");
    lost(PytestInContainer, true, "lookup-then-run-missing");
    lost(NodeInContainer, true, "lookup-then-run-missing");
}

const RUN: &str = "WHERE id=(SELECT run_id FROM results WHERE key=?1 LIMIT 1)";

/// The first worktree has four states behind it, and the store has lost
/// something of each. `own`: it gets them back itself, not the second one.
fn damaged(runner: Runner, own: bool) {
    let mark = if runner == NodeInContainer { "//" } else { "#" };
    let text = |n: usize, red| {
        let test = if red { fail(runner) } else { pass(runner) };
        format!("{test}\n{mark} {n}\n")
    };
    let gone = format!("DELETE FROM runs {RUN}");
    // What TypeScript and older betas write.
    let no_record =
        format!(r#"UPDATE runs SET test_files=replace(test_files,'"sets"','"x"') {RUN}"#);
    let passed = "UPDATE results SET outcome='pass' WHERE key=?1".to_string();
    let states = [
        (false, no_record),
        (true, passed),
        (false, gone.clone()),
        (false, gone),
    ];
    let two = Two::new(runner, &text(0, false));
    let main = &two.repo.root;
    let first = two.start(main);
    let mut there: Vec<Known> = vec![];
    for (n, (red, _)) in states.iter().enumerate() {
        // A save ends an open run of the file, also with the same text.
        if n > 0 {
            two.write(main, &text(n, *red));
        }
        let known = current(&first, there.last());
        assert_eq!(failed(&known), *red);
        there.push(known);
    }
    end_all([first]);
    let db = two.repo.fault_db();
    for ((_, sql), known) in states.iter().zip(&there) {
        assert!(db.execute(sql, [&known.key]).unwrap() > 0, "{sql}");
    }
    let root = if own { main } else { &two.peer };
    let (told, mut ran) = (news(&two, root).len(), two.runs(root));
    two.write(root, &text(3, false));
    let h = two.start(root);
    let mut last = None;
    for n in [3, 0, 1, 2] {
        let (red, sql) = &states[n];
        if last.is_some() {
            two.write(root, &text(n, *red));
        }
        let here = current(&h, last.as_ref());
        let case = format!("{runner:?} {own} {sql}");
        assert_eq!(here.key, there[n].key, "{case}");
        assert_eq!(here.run.worktree, id(root), "{case}");
        assert_ne!(here.run.run_id, there[n].run.run_id, "{case}");
        assert_eq!(failed(&here), *red, "{case}");
        // A new failure runs once more, but never twice at the same key.
        ran += 1 + i64::from(*red && !own);
        assert_eq!(two.runs(root), ran, "{case}");
        last = Some(here);
    }
    let news = news(&two, root).split_off(told);
    assert_eq!(news, ["pass-to-fail", "fail-to-pass"], "{runner:?} {own}");
    end_all([h]);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_stored_set_without_its_record_or_run_is_not_taken_over() {
    for runner in [Pytest, PytestInContainer, NodeInContainer] {
        damaged(runner, false);
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_earlier_set_without_its_record_or_run_runs_again() {
    for runner in [Pytest, PytestInContainer, NodeInContainer] {
        damaged(runner, true);
    }
}

/// The stand-in that `python.rs` has for pytest runs one test of a file.
fn stand_in(root: &Path) -> bool {
    let ask = "import pytest,sys;sys.exit(pytest.__version__=='fixture')";
    let mut python = Command::new(root.join(".venv/bin/python"));
    !python.args(["-c", ask]).status().unwrap().success()
}

/// The tests of the file by name, and whether each fails.
fn tests(runner: Runner, all: &[(&str, bool)]) -> String {
    let one = |(name, red): &(&str, bool)| match runner {
        NodeInContainer => {
            let body = if *red { "throw Error('red')" } else { "" };
            format!("test('{name}',()=>{{{body}}});")
        }
        _ if *red => format!("def test_{name}():\n    assert False\n"),
        _ => format!("def test_{name}():\n    assert True\n"),
    };
    let import = match runner {
        NodeInContainer => "import test from 'node:test';",
        _ => "",
    };
    import.to_string() + &all.iter().map(one).collect::<String>()
}

/// 032-655. The clean-up keeps the newest result of the main worktree for each
/// check, so an earlier set loses only its failure. It is no pass here.
#[test]
#[ignore = "requires paired Node executables"]
fn a_set_that_lost_its_failure_is_no_pass_in_the_second_worktree() {
    for runner in [Pytest, PytestInContainer, NodeInContainer] {
        let red = tests(runner, &[("one", false), ("two", true)]);
        let green = tests(runner, &[("one", false), ("two", false)]);
        let one = tests(runner, &[("one", false)]);
        let two = Two::new(runner, &red);
        let (main, peer) = (&two.repo.root, &two.peer);
        if runner != NodeInContainer && stand_in(main) {
            continue;
        }
        let first = two.start(main);
        let old = current(&first, None);
        assert!(failed(&old), "{runner:?}");
        let mut last = old.clone();
        for text in [&green, &one, &red] {
            two.write(main, text);
            last = current(&first, Some(&last));
        }
        assert_eq!(last.run, old.run, "{runner:?}: a whole set is good");
        prune(&two);
        two.write(peer, &one);
        forced(&two, peer);
        two.write(main, &one);
        last = current(&first, Some(&last));
        prune(&two);
        let sql = "SELECT c.kind FROM results r JOIN checks c ON c.id=r.check_id
            WHERE r.key=? AND r.outcome='pass' ORDER BY 1";
        let kept: Vec<String> = two.repo.read(|tx| {
            tx.prepare(sql)?
                .query_map([&old.key], |r| r.get(0))?
                .collect()
        });
        assert_eq!(kept, ["file", "test"], "{runner:?}");

        let second = two.start(peer);
        assert_eq!(current(&second, None).key, last.key);
        let ran = two.runs(peer);
        two.write(peer, &red);
        let here = current(&second, Some(&last));
        assert_eq!(here.key, old.key, "{runner:?}");
        assert!(failed(&here), "{runner:?}");
        assert_eq!(here.run.worktree, id(peer), "{runner:?}");
        // Its new failure ran once more.
        assert_eq!(two.runs(peer), ran + 2, "{runner:?}");
        end_all([second, first]);
    }
}
