//! 032-734: each pytest run asks for its producer again when it ends. While
//! nothing changed, that builds no import graph and compiles no library again.
use super::lanes::{FAIL, PASS, Watched};
use super::native::registration;
use super::python::python;
use super::*;

const FILES: [&str; 4] = ["a", "b", "c", "d"];

/// Test files that each import a module, and a Python that counts the graphs.
fn project(name: &str) -> Scratch {
    let t = Scratch::new(name);
    python(&t);
    t.write("squeal.config.json", r#"{"pytest":[{"name":"py","include":["test_?.py"],"batchSize":1}],"runner":{"tierSize":2},"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    for name in FILES {
        t.write(&format!("mod_{name}.py"), "N = 1\n");
        t.write(
            &format!("test_{name}.py"),
            &format!("import mod_{name}\ndef test_it():\n    assert mod_{name}.N == 1\n"),
        );
    }
    let bin = t.0.join("repo/.venv/bin");
    let real = fs::canonicalize(bin.join("python")).unwrap();
    for name in ["python", "python3"] {
        let _ = fs::remove_file(bin.join(name));
    }
    std::os::unix::fs::symlink(real, bin.join("python3")).unwrap();
    let log = t.0.join("graphs");
    t.write(
        ".venv/bin/python",
        &format!(
            "#!/bin/sh\ncase \"$*\" in *squeal-graph*) echo graph >> '{}';; esac\nexec '{}' \"$@\"\n",
            log.display(),
            bin.join("python3").display()
        ),
    );
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    fs::set_permissions(bin.join("python"), mode).unwrap();
    t
}
fn graphs(t: &Scratch) -> usize {
    let text = fs::read_to_string(t.0.join("graphs")).unwrap_or_default();
    text.lines().count()
}
fn started(t: &Scratch) -> Watched {
    let e = WorktreeEngine::start(registration(t), Seed::default(), 0).unwrap();
    let mut w = Watched::new(e);
    w.settled();
    w
}

#[test]
fn runs_that_follow_each_other_build_one_graph() {
    let t = project("py-again");
    let w = started(&t);
    for name in FILES {
        assert_eq!(w.said(&format!("test_{name}.py")), [PASS]);
    }
    // The first look at the worktree is a change too, so the start builds two.
    assert_eq!(graphs(&t), 2);
    w.e.shutdown().unwrap();
}

/// The kept graph counts for the files that it was built from only.
#[test]
fn an_edit_builds_the_graph_again() {
    let t = project("py-edited");
    let mut w = started(&t);
    t.write("mod_a.py", "from mod_new import N\n");
    t.write("mod_new.py", "N = 1\n");
    w.e.reconcile();
    w.until("the import", |w| w.said("test_a.py").len() == 2);
    w.settled();
    let before = graphs(&t);
    assert!(before > 1);
    // Only the new graph knows that the test reads this file.
    t.write("mod_new.py", "N = 2\n");
    w.e.reconcile();
    w.until("the edit", |w| w.said("test_a.py").contains(&FAIL));
    w.settled();
    assert!(graphs(&t) > before);
    assert_eq!(w.said("test_a.py").last(), Some(&FAIL));
    assert_eq!(w.said("test_b.py"), [PASS]);
    w.e.shutdown().unwrap();
}

/// The Python changes while a run is open. No file of git shows it.
#[test]
fn a_python_that_changed_during_a_run_is_read_again() {
    let t = project("py-moved");
    let wait = t.0.join("hold");
    fs::write(&wait, "").unwrap();
    t.write(
        "test_a.py",
        &format!(
            "import mod_a, os, time\ndef test_it():\n    open({0:?}, 'w').close()\n    while os.path.exists({1:?}): time.sleep(.01)\n",
            t.0.join("began"),
            wait
        ),
    );
    let mut w = Watched::new(WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap());
    w.until("a run", |_| t.0.join("began").exists());
    let before = graphs(&t);
    let config = t.0.join("repo/.venv/pyvenv.cfg");
    let text = fs::read_to_string(&config).unwrap();
    fs::write(&config, format!("{text}moved = 1\n")).unwrap();
    fs::remove_file(&wait).unwrap();
    w.settled();
    assert!(graphs(&t) > before);
    assert_eq!(w.said("test_a.py").last(), Some(&PASS));
    assert!(w.said("test_a.py").len() > 1, "{:?}", w.said("test_a.py"));
    w.e.shutdown().unwrap();
}
