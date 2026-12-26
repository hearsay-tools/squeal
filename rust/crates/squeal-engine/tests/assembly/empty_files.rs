//! 032-915: a file with no test in it has a result like any other. It runs
//! once, and does not hide a file that could not load.
use super::lanes::{FAIL, PASS, Watched};
use super::native::registration;
use super::python::python;
use super::*;

/// The empty file leaves a marker outside the worktree each time it loads.
fn check(t: &Scratch, reg: Registration, expected: &[(&str, (Decision, Option<Outcome>))]) {
    let mut w = Watched::new(WorktreeEngine::start(reg, Seed::default(), 0).unwrap());
    w.settled();
    // Nothing is left to run for whoever asks for the whole suite.
    let files: Vec<_> = (w.e.status().files.iter())
        .map(|f| f.file.clone())
        .collect();
    assert_eq!(files.len(), expected.len());
    w.e.request(&files, 500).unwrap();
    w.settled();
    for (path, said) in expected {
        assert_eq!(w.said(path), [*said], "{path}");
        if *path == "b.test.mjs" || *path == "test_b.py" {
            assert_eq!(fs::read_to_string(t.0.join(path)).unwrap(), "x");
        }
    }
    w.e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_node_test_file_without_a_test_runs_once() {
    let t = Scratch::new("empty-node");
    let says = |name: &str| {
        let at = squeal_json::Value::from(t.0.join(name).to_str().unwrap());
        format!("import fs from 'node:fs';fs.appendFileSync({at},'x');")
    };
    t.write("b.test.mjs", &says("b.test.mjs"));
    t.write(
        "c.test.mjs",
        &(says("c.test.mjs") + "throw Error('at load');"),
    );
    t.write("d.test.mjs", "import './nothing.mjs';");
    let expected = [
        ("a.test.mjs", PASS),
        ("b.test.mjs", PASS),
        ("c.test.mjs", FAIL),
        ("d.test.mjs", FAIL),
    ];
    check(&t, t.reg(), &expected);
}

#[test]
#[ignore = "requires Python"]
fn a_pytest_file_without_a_test_runs_once() {
    let t = Scratch::new("empty-pytest");
    python(&t);
    t.write("squeal.config.json", r#"{"pytest":[{"name":"py","include":["test_?.py"]}],"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    let at = squeal_json::Value::from(t.0.join("test_b.py").to_str().unwrap());
    t.write("test_a.py", "def test_a(): pass\n");
    t.write("test_b.py", &format!("open({at}, 'a').write('x')\n"));
    t.write("test_c.py", "import nothing_like_this\n");
    t.write("test_d.py", "def test_d(:\n");
    let expected = [
        ("test_a.py", PASS),
        ("test_b.py", PASS),
        ("test_c.py", FAIL),
        ("test_d.py", FAIL),
    ];
    check(&t, registration(&t), &expected);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_name_filter_can_hide_every_node_test() {
    let t = Scratch::new("filtered-node");
    t.write("squeal.config.json", r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"],"argv":["--test-name-pattern=nothing"]}],"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    let mut w = Watched::new(WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap());
    w.until("filtered result", |w| !w.batches.is_empty());
    assert_eq!(w.said("a.test.mjs")[0].0, Decision::Missing);
    w.e.shutdown().unwrap();
}

#[test]
#[ignore = "requires Python"]
fn silently_dropped_pytest_items_are_not_an_empty_pass() {
    let t = Scratch::new("dropped-pytest");
    python(&t);
    t.write("test_sample.py", "def test_sample(): assert False\n");
    t.write(
        "conftest.py",
        "def pytest_collection_modifyitems(items): items.clear()\n",
    );
    let mut w = Watched::new(WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap());
    w.until("dropped items", |w| !w.batches.is_empty());
    assert_eq!(w.said("test_sample.py")[0].0, Decision::Missing);
    w.e.shutdown().unwrap();
}
