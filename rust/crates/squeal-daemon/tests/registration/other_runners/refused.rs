//! What still needs a run here.
use super::*;

/// 001-170: a failure elsewhere is no evidence here (032-651).
#[test]
fn a_failure_of_another_worktree_runs_here_first() {
    for runner in [Pytest, PytestInContainer] {
        let two = Two::new(runner, fail(runner));
        let first = two.start(&two.repo.root);
        let there = current(&first, None);
        let second = two.start(&two.peer);
        let here = current(&second, None);
        assert_eq!(here.key, there.key, "{runner:?}");
        assert_eq!(here.run.worktree, id(&two.peer), "{runner:?}");
        assert!(failed(&here));
        assert_eq!(two.runs(&two.peer), 1, "{runner:?}");
        end_all([second, first]);
    }
}

/// The first worktree's pass is wrong in the second one for `red` cases.
#[test]
fn a_result_of_another_install_or_source_is_not_taken_over() {
    const TEST: &str = "import helper\ndef test_works(pytestconfig):
    assert helper.OK and pytestconfig.pluginmanager.hasplugin('demo')\n";
    let both = |t: &Scratch| {
        python::plugin(t);
        t.write("helper.py", "OK = True\n");
    };
    type Change = fn(&Scratch);
    let cases: [(&str, bool, Change); 5] = [
        ("package", false, |t| {
            fs::write(python::site(t).join("extra.py"), "").unwrap();
        }),
        ("version", false, |t| {
            let site = python::site(t);
            fs::rename(site.join("demo-1.dist-info"), site.join("demo-2.dist-info")).unwrap();
        }),
        ("entry point", true, |t| {
            let entry = python::site(t).join("demo-1.dist-info/entry_points.txt");
            fs::write(entry, python::OTHER).unwrap();
        }),
        (".pth", false, |t| {
            fs::write(python::site(t).join("extra.pth"), "# other\n").unwrap();
        }),
        ("source", true, |t| t.write("helper.py", "OK = False\n")),
    ];
    for runner in [Pytest, PytestInContainer] {
        for (name, red, change) in cases {
            let two = Two::with(runner, TEST, both, change);
            let first = two.start(&two.repo.root);
            let there = current(&first, None);
            assert!(!failed(&there), "{runner:?} {name}");
            let second = two.start(&two.peer);
            let here = current(&second, None);
            assert_ne!(here.key, there.key, "{runner:?} {name}");
            assert_eq!(here.run.worktree, id(&two.peer), "{runner:?} {name}");
            assert_eq!(failed(&here), red, "{runner:?} {name}");
            assert_eq!(two.runs(&two.peer), 1, "{runner:?} {name}");
            end_all([second, first]);
        }
    }
}

const EGG: &str = "demo-1.egg-info/entry_points.txt";

/// `python -m venv` writes the path of the environment into `pyvenv.cfg`. The
/// key then tells the two worktrees apart, also where nothing else in it does.
fn names_its_worktree(red: bool, change: fn(&Scratch)) {
    const TEST: &str = "import package\ndef test_works(pytestconfig):
    assert package.OK and pytestconfig.pluginmanager.hasplugin('demo')\n";
    let both = |t: &Scratch| {
        let root = t.0.join("repo").canonicalize().unwrap();
        let cfg = root.join(".venv/pyvenv.cfg");
        let text = fs::read_to_string(&cfg).unwrap();
        let line = format!("command = python3 -m venv {}/.venv", root.display());
        fs::write(cfg, format!("{text}\n{line}\n")).unwrap();
        let site = python::site(t);
        fs::write(site.join("package.py"), "OK = True\n").unwrap();
        fs::write(site.join("hook_one.py"), "").unwrap();
        fs::create_dir(site.join("demo-1.egg-info")).unwrap();
        fs::write(site.join(EGG), python::DEMO).unwrap();
    };
    for runner in [Pytest, PytestInContainer] {
        let two = Two::with(runner, TEST, both, change);
        let first = two.start(&two.repo.root);
        let there = current(&first, None);
        assert!(!failed(&there), "{runner:?}");
        let second = two.start(&two.peer);
        let here = current(&second, None);
        assert_eq!(here.run.worktree, id(&two.peer), "{runner:?}");
        assert_ne!(here.key, there.key, "{runner:?}");
        assert_eq!(failed(&here), red, "{runner:?}");
        assert_eq!(two.runs(&two.peer), 1, "{runner:?}");
        end_all([second, first]);
    }
}

#[test]
fn an_environment_that_names_its_worktree_runs_here() {
    names_its_worktree(false, |_| {});
}

#[test]
fn a_package_at_the_same_version_runs_where_the_environment_names_its_worktree() {
    names_its_worktree(true, |t| {
        fs::write(python::site(t).join("package.py"), "OK = False\n").unwrap();
    });
}

#[test]
fn an_egg_entry_point_runs_where_the_environment_names_its_worktree() {
    names_its_worktree(true, |t| {
        fs::write(python::site(t).join(EGG), python::OTHER).unwrap();
    });
}

/// The listing cannot name what such a test imports.
#[test]
#[ignore = "requires paired Node executables"]
fn a_computed_import_runs_here() {
    let python = "import importlib\nNAME = 'help' + 'er'\n
def test_works():\n    assert importlib.import_module(NAME).OK\n";
    let node = "import test from 'node:test';const name=['.','helper.mjs'].join('/');
        const {OK}=await import(name);test('works',()=>{if(!OK)throw Error()});";
    for (runner, test) in [
        (Pytest, python),
        (PytestInContainer, python),
        (NodeInContainer, node),
    ] {
        let both = |t: &Scratch| {
            t.write("helper.py", "OK = True\n");
            t.write("helper.mjs", "export const OK=true;\n");
        };
        let two = Two::with(runner, test, both, |_| {});
        let first = two.start(&two.repo.root);
        current(&first, None);
        let second = two.start(&two.peer);
        let here = current(&second, None);
        assert_eq!(here.run.worktree, id(&two.peer), "{runner:?}");
        assert_eq!(two.runs(&two.peer), 1, "{runner:?}");
        end_all([second, first]);
    }
}

/// The first worktree has the input that a run makes, the second one does not:
/// the same key, but only a run can show that input there.
#[test]
fn a_pass_is_not_taken_over_where_the_run_makes_an_input() {
    use squeal_store::repos::TestFileRef;
    for runner in [Pytest, PytestInContainer] {
        let two = Two::new(runner, pass(runner));
        let config = fs::read_to_string(two.repo.root.join("squeal.config.json")).unwrap();
        let runtime = r#"{"runtimeFiles":[{"project":"app","tests":["test_x.py"],
            "paths":["runtime"],"createdByRun":true}],"#;
        for root in [&two.repo.root, &two.peer] {
            let text = config.replacen('{', runtime, 1);
            fs::write(root.join("squeal.config.json"), text).unwrap();
        }
        fs::write(two.repo.root.join("runtime"), "made").unwrap();
        let first = two.start(&two.repo.root);
        first.refresh(false, end()).unwrap();
        first
            .request(vec![TestFileRef::new("app", "test_x.py")], 500, end())
            .unwrap();
        let there = current(&first, None);
        let second = two.start(&two.peer);
        wait(|| two.runs(&two.peer) > 0 && !second.last().unwrap().running);
        let here = second.status(true, end()).unwrap().detail.unwrap();
        assert_eq!(Some(&here.files[0].key), there.key.as_ref(), "{runner:?}");
        let known = here.files[0].known.as_ref();
        assert!(known.is_none_or(|k| k.run != there.run), "{runner:?}");
        end_all([second, first]);
    }
}

/// Neither waits for the other: each has the pass, from one run or two.
#[test]
fn both_worktrees_can_start_at_once() {
    for runner in [Pytest, PytestInContainer] {
        let two = Two::new(runner, pass(runner));
        let both = [&two.repo.root, &two.peer].map(|root| two.start(root));
        let [one, other] = both.each_ref().map(|h| current(h, None));
        assert_eq!(one.key, other.key, "{runner:?}");
        assert!(!failed(&one) && !failed(&other), "{runner:?}");
        let runs = two.runs(&two.repo.root) + two.runs(&two.peer);
        assert!((1..=2).contains(&runs), "{runner:?} {runs}");
        end_all(both);
    }
}

/// The first worktree's result goes, or gives way to another one, after the
/// second one has found it and before it has it. What was found was whole and
/// of this very state, so it stands, and nothing of the later rows with it.
#[test]
fn a_result_that_changes_before_it_is_adopted_stands_as_it_was_found() {
    use journal::{commit, drive};
    use squeal_engine::assembly::Write;
    let gone = "DELETE FROM meta WHERE key LIKE 'dev.results.%'";
    for sql in [
        "DELETE FROM results",
        "UPDATE results SET outcome='fail'",
        "UPDATE known_states SET outcome='fail'",
    ] {
        let two = Two::new(Pytest, pass(Pytest));
        let first = two.start(&two.repo.root);
        let there = current(&first, None);
        end_all([first]);
        let mut j = two.repo.at(&two.peer, "second");
        let found = there.clone();
        j.engine_mut().dormant_results(move |files| {
            let at = |(_, key): &&(_, String)| Some(key) == found.key.as_ref();
            let hit = files.iter().find(at).map(|(f, _)| f.clone());
            Ok(hit.map(|f| (f, found.clone())).into_iter().collect())
        });
        drive(&mut j, |j| {
            matches!(j.engine().pending(), Some((_, Write::Inventory(_))))
        });
        assert_eq!(j.engine().pending_inherited().len(), 1, "{sql}");
        let db = two.repo.fault_db();
        assert!(db.execute(sql, []).unwrap() > 0, "{sql}");
        assert!(db.execute(gone, []).unwrap() > 0, "{sql}");
        commit(&mut j);
        let here = j.engine().status().files.remove(0);
        assert!(here.current, "{sql}");
        assert_eq!(here.known.as_ref(), Some(&there), "{sql}");
        let stored = two
            .repo
            .read(|tx| squeal_daemon::results::load(tx, &id(&two.peer)));
        assert_eq!(stored[0].1, there, "{sql}");
        assert_eq!(two.runs(&two.peer), 0, "{sql}");
        j.retire().unwrap();
    }
}
