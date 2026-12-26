//! 032-741. A result of this worktree from before a restart stands as a taken
//! one does: at its key, through the same guard.
use super::super::edit_first::{self, begun, test};
use super::super::first_part::{Log, restart_over};
use super::super::start_cut::stored;
use super::stored::finder;
use super::*;
use squeal_store::repos::TestFileRef;

/// The state ran, and its daemon stopped.
fn ran(t: &Scratch) -> Seed {
    let mut e = start(t, Seed::default());
    result(&mut e, 0);
    assert!(e.status().files[0].current);
    stored(e)
}
fn start(t: &Scratch, seed: Seed) -> WorktreeEngine {
    WorktreeEngine::start(registration(t), seed, 0).unwrap()
}
fn key(seed: &Seed) -> Option<&String> {
    seed.known[0].1.key.as_ref()
}
fn edit(t: &Scratch, text: &str) {
    let old = fs::read_to_string(t.0.join("repo/test_sample.py")).unwrap();
    t.write("test_sample.py", &format!("{old}{text}"));
}

/// Also one that the daemon before had taken from another worktree.
#[test]
fn result_from_before_a_restart_is_current_without_a_run() {
    for taken in [false, true] {
        let t = Scratch::new("restored");
        python(&t);
        let mut seed = ran(&t);
        if taken {
            seed.known[0].1.run.worktree = "elsewhere".into();
        }
        let known = seed.known.clone();
        let inherited = if taken {
            std::mem::take(&mut seed.known)
        } else {
            vec![]
        };
        let mut e = start(&t, seed);
        e.restore_inherited(inherited).unwrap();
        inventory(&mut e, |_| {});
        for at in [1234, 1235] {
            let file = e.status().files.remove(0);
            assert!(file.current, "{taken}");
            assert_eq!(file.known.as_ref(), Some(&known[0].1));
            assert!(e.confirm_inputs(at).unwrap());
        }
        // Nothing is left to run.
        assert!(e.quiet().unwrap());
        // A later change of the install withdraws it.
        install(&t);
        assert!(!e.confirm_inputs(1236).unwrap());
        assert!(!e.status().files[0].current);
        e.shutdown().unwrap();
    }
}

#[test]
fn change_while_the_daemon_was_down_needs_a_run() {
    changed_while_down(python);
}

/// The same behind a link that leaves the worktree (032-925).
#[test]
fn change_of_a_linked_environment_while_the_daemon_was_down_needs_a_run() {
    changed_while_down(|t| {
        python(t);
        crate::linked_python::move_out(t, "one");
    });
}

fn changed_while_down(environment: fn(&Scratch)) {
    type Change = fn(&Scratch);
    let cases: [(&str, bool, Change); 6] = [
        ("package", false, |t| {
            fs::write(site(t).join("extra.py"), "").unwrap();
        }),
        ("version", false, |t| {
            let [old, new] = ["demo-1.dist-info", "demo-2.dist-info"].map(|d| site(t).join(d));
            fs::rename(old, new).unwrap();
        }),
        ("entry point", true, |t| {
            let entry = site(t).join("demo-1.dist-info/entry_points.txt");
            fs::write(entry, python::OTHER).unwrap();
        }),
        ("environment", false, |t| {
            let cfg = t.0.join("repo/.venv/pyvenv.cfg");
            let text = fs::read_to_string(&cfg).unwrap();
            fs::write(cfg, format!("{text}prompt = other\n")).unwrap();
        }),
        ("test", true, |t| edit(t, "    assert False\n")),
        ("conftest", true, |t| {
            t.write(
                "conftest.py",
                "import pytest\n@pytest.fixture(autouse=True)\ndef broken(): assert False\n",
            );
        }),
    ];
    for (name, red, change) in cases {
        let t = Scratch::new("restored-changed");
        environment(&t);
        python::plugin(&t);
        t.write(
            "test_sample.py",
            "def test_sample(pytestconfig):\n    assert pytestconfig.pluginmanager.hasplugin('demo')\n",
        );
        let seed = ran(&t);
        let before = key(&seed).cloned();
        change(&t);
        let mut e = start(&t, seed);
        inventory(&mut e, |_| {});
        let file = e.status().files.remove(0);
        assert!(!file.current, "{name}");
        assert_ne!(Some(file.key), before, "{name}");
        let own = result(&mut e, 0);
        assert_eq!(own.files[0].decision, Decision::Accepted, "{name}");
        let failed = own.files[0]
            .states
            .iter()
            .any(|s| s.outcome == Outcome::Fail);
        assert_eq!(failed, red, "{name}");
        e.shutdown().unwrap();
    }
}

#[test]
fn failure_from_before_a_restart_stays_and_its_fix_is_news() {
    let t = Scratch::new("restored-failure");
    python(&t);
    let pass = fs::read_to_string(t.0.join("repo/test_sample.py")).unwrap();
    edit(&t, "    assert False\n");
    let mut e = start(&t, ran(&t));
    inventory(&mut e, |_| {});
    let file = e.status().files.remove(0);
    assert!(file.current);
    let states = file.known.unwrap().states;
    assert!(states.iter().any(|s| s.outcome == Outcome::Fail));
    assert!(e.quiet().unwrap());
    t.write("test_sample.py", &pass);
    let fixed = result(&mut e, 30_000);
    let news = fixed.files[0].transitions.iter();
    assert!(news.clone().any(|n| n.to == Outcome::Pass), "{fixed:?}");
    e.shutdown().unwrap();
}

#[test]
fn result_that_says_nothing_is_not_current_after_a_restart() {
    let t = Scratch::new("restored-unknown");
    python(&t);
    let seed = ran(&t);
    let known = seed.known[0].clone();
    for case in ["unknown", "timeout", "empty"] {
        let (file, mut known) = known.clone();
        match case {
            "unknown" => known.states[0].outcome = Outcome::Unknown,
            // As a run that was cut is stored.
            "timeout" => {
                known.key = None;
                known
                    .states
                    .iter_mut()
                    .for_each(|s| s.outcome = Outcome::Unknown);
            }
            _ => known.states.clear(),
        }
        let seed = Seed {
            known: vec![(file, known)],
            ..Seed::default()
        };
        let mut e = start(&t, seed);
        inventory(&mut e, |_| {});
        assert!(!e.status().files[0].current, "{case}");
        assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
        assert!(e.status().files[0].current, "{case}");
        e.shutdown().unwrap();
    }
}

/// The key does not hold the finder. This engine sees it change while another
/// text of the test is there, and the undo comes back to the stored result. It
/// is in doubt also when the finder is as it was.
#[test]
fn install_seen_to_change_at_its_key_needs_a_run_after_a_restart() {
    for finders in [&[][..], &["# another\n"], &["# another\n", "# initial\n"]] {
        let t = Scratch::new("restored-finder");
        python(&t);
        let path = finder(&t);
        let seed = ran(&t);
        let before = key(&seed).cloned();
        let text = fs::read_to_string(t.0.join("repo/test_sample.py")).unwrap();
        edit(&t, "# edit\n");
        let mut e = start(&t, seed);
        inventory(&mut e, |_| {});
        assert_ne!(Some(&e.status().files[0].key), before.as_ref());
        for text in finders {
            fs::write(&path, text).unwrap();
            e.reconcile();
            inventory(&mut e, |_| {});
        }
        t.write("test_sample.py", &text);
        e.reconcile();
        inventory(&mut e, |_| {});
        let back = e.status().files.remove(0);
        assert_eq!(Some(back.key), before);
        assert_eq!(back.current, finders.is_empty());
        e.shutdown().unwrap();
    }
}

/// The same while another package is there, which moves the key. The finder
/// stays as it is when the package goes.
#[test]
fn install_seen_to_change_at_another_key_needs_a_run_after_a_restart() {
    for change in [false, true] {
        let t = Scratch::new("restored-both");
        python(&t);
        let path = finder(&t);
        let seed = ran(&t);
        let before = key(&seed).cloned();
        let mut e = start(&t, seed);
        inventory(&mut e, |_| {});
        assert!(e.status().files[0].current);
        let extra = site(&t).join("extra.py");
        fs::write(&extra, "").unwrap();
        if change {
            fs::write(&path, "# another finder\n").unwrap();
        }
        e.reconcile();
        inventory(&mut e, |_| {});
        assert_ne!(Some(&e.status().files[0].key), before.as_ref());
        fs::remove_file(extra).unwrap();
        e.reconcile();
        inventory(&mut e, |_| {});
        let back = e.status().files.remove(0);
        assert_eq!(Some(back.key), before);
        assert_eq!(back.current, !change);
        e.shutdown().unwrap();
    }
}

/// The daemon before had queued it, maybe for an install that it saw change.
/// An edit and its undo take the place in the queue, not the doubt.
#[test]
fn result_that_the_daemon_before_would_not_trust_needs_a_run() {
    for undo in [false, true] {
        let t = Scratch::new("restored-owed");
        python(&t);
        let seed = ran(&t);
        let (file, before) = (seed.known[0].0.clone(), key(&seed).cloned());
        let text = fs::read_to_string(t.0.join("repo/test_sample.py")).unwrap();
        let mut e = start(&t, seed);
        e.owe([file]);
        inventory(&mut e, |_| {});
        assert!(!e.status().files[0].current, "{undo}");
        if undo {
            edit(&t, "# edit\n");
            e.reconcile();
            inventory(&mut e, |_| {});
            t.write("test_sample.py", &text);
            e.reconcile();
            inventory(&mut e, |_| {});
            assert!(!e.status().files[0].current, "{undo}");
        }
        assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
        let file = e.status().files.remove(0);
        assert!(file.current, "{undo}");
        assert_eq!(Some(file.key), before);
        e.shutdown().unwrap();
    }
}

/// An edit at the start puts the test that it names ahead of the listing. No
/// pytest file is in such a first part, and the whole list finds its result.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn result_from_before_a_restart_stands_after_a_first_part() {
    let t = Scratch::new("restored-first");
    python(&t);
    t.write("squeal.config.json", r#"{"pytest":[{"name":"py","include":["test_sample.py"]}],"nodeTest":[{"name":"app","include":["t*.test.mjs"]}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-only"}}"#);
    for n in 0..3 {
        t.write(&test(n), "import test from 'node:test';test('x',()=>{});");
    }
    let mut e = restart_over(&t, Seed::default(), 1);
    let mut log = Log::default();
    log.until(&mut e, |_, e| e.status().ready);
    let file = TestFileRef::new("py", "test_sample.py");
    e.request(std::slice::from_ref(&file), 60_000).unwrap();
    log.until(&mut e, |log, _| !log.runs.is_empty());
    let mut e = restart_over(&t, stored(e), 1);
    begun(&mut e);
    edit_first::edit(&t, &mut e, &test(0));
    let mut log = Log::default();
    log.rest(&mut e);
    assert_eq!(log.first_parts(), [[test(0)]], "{:?}", log.lists);
    assert_eq!(log.runs, [[test(0)]]);
    let py = e.status().files.into_iter().find(|f| f.file == file);
    assert!(py.unwrap().current);
    e.shutdown().unwrap();
}
