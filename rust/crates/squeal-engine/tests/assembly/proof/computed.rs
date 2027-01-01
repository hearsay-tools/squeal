//! 032-740. An import whose name is computed. No key can hold the file it
//! loads before a run has loaded it. The run says so, and its result is kept
//! under the key that holds it, or refused.
use super::{
    graph::{assert_note, assert_stored},
    *,
};
use crate::python_kit::inventory_paths;

const CONFIG: &str = r#"{"pytest":[{"name":"py","include":["test_*.py"]}],"baseline":{"onStart":"lookup-then-run-missing"}}"#;
const HIDDEN: &str = "hidden.py";

/// Where the computed import is, and what it needs beside it.
fn project(source: &str) -> Scratch {
    let t = Scratch::new("computed");
    python(&t);
    t.write("squeal.config.json", CONFIG);
    t.write(HIDDEN, "value = 1\n");
    let load = "import builtins\nimport importlib\nname = 'hidden'\nbuiltins.answer = importlib.import_module(name).value\n";
    let import = match source {
        "test_sample.py" => {
            t.write(source, "import importlib\ndef test_sample():\n    name = 'hidden'\n    assert importlib.import_module(name).value == 1\n");
            return t;
        }
        "loader.py" => "import loader\n",
        "setup_hook.py" => {
            let config = CONFIG.replace("}],", r#","args":["-p","setup_hook"]}],"#);
            t.write("squeal.config.json", &config);
            ""
        }
        _ => "",
    };
    t.write(source, load);
    let test = format!("{import}def test_sample(): assert answer == 1\n");
    t.write("test_sample.py", &test);
    t
}

fn start(t: &Scratch) -> WorktreeEngine {
    let mut e = WorktreeEngine::start(registration(t), Seed::default(), 0).unwrap();
    e.enable_kit();
    e
}

#[test]
fn k4_and_k10_in_a_test() {
    kept("test_sample.py");
}
#[test]
fn k5_in_a_module() {
    kept("loader.py");
}
#[test]
fn k5_in_a_conftest() {
    kept("conftest.py");
}
#[test]
fn k5_in_a_plugin() {
    kept("setup_hook.py");
}

/// A result is kept, also after a restart, and an edit of the file that only the computed import names is found.
fn kept(source: &str) {
    let t = project(source);
    let note = format!("{source}:4: dynamic import_module");
    let mut e = start(&t);
    let walk = inventory_paths(&mut e, "test_sample.py");
    let mut named = walk.file.iter().chain(&walk.project);
    assert!(!named.any(|p| p == HIDDEN));
    assert_note(&e, Some(&note));
    let sent = e.status().files[0].key.clone();
    // What a plugin loads is of the project: the environment of the key grew,
    // so the first run is not one of the new key, and there is a second.
    let plugin = source == "setup_hook.py";
    let observed = python_kit::learned(&mut e, !plugin, &walk.file);
    if plugin {
        assert_stored(&mut e, Outcome::Pass);
    }
    let row = e.status().files.remove(0);
    assert!(row.current, "{row:?}");
    assert_ne!(row.key, sent, "stored under the key that holds {HIDDEN}");
    assert_note(&e, Some(&note));
    e.shutdown().unwrap();
    let mut e = python_kit::restart(&t, observed);
    let walk = inventory_paths(&mut e, "test_sample.py");
    let named = if plugin { walk.project } else { walk.file };
    assert!(named.iter().any(|p| p == HIDDEN), "{named:?}");
    assert_eq!(row.key, e.status().files[0].key);
    assert_stored(&mut e, Outcome::Pass);
    t.write(HIDDEN, "value = 2\n");
    e.reconcile();
    let fail = assert_stored(&mut e, Outcome::Fail);
    assert_ne!(fail.files[0].key, row.key);
    assert_note(&e, Some(&note));
    e.shutdown().unwrap();
}

/// A test that loads the hidden file, says what it read, and ends once
/// `gate` is gone. It waits for `door` before it loads.
fn gated() -> Scratch {
    let t = project("test_sample.py");
    t.write(
        "test_sample.py",
        "import importlib, os, time
def say(name, text):
    with open(os.path.join('..', name), 'a') as f: f.write(f'{text}\\n')
def wait(name):
    while os.path.exists(os.path.join('..', name)): time.sleep(.01)
def test_sample():
    name = 'hidden'
    say('begun', '')
    wait('door')
    value = importlib.import_module(name).value
    say('read', value)
    wait('gate')
    assert value == 1
",
    );
    fs::write(t.0.join("gate"), "").unwrap();
    t
}
fn open(t: &Scratch, name: &str) {
    fs::remove_file(t.0.join(name)).unwrap();
}
fn said(t: &Scratch, name: &str) -> String {
    fs::read_to_string(t.0.join(name)).unwrap_or_default()
}
/// The run goes on, and has not ended.
fn until_said(e: &mut WorktreeEngine, t: &Scratch, name: &str, text: &str) {
    until(|| {
        assert!(pump(e, 0).is_none(), "{:?}", e.status());
        said(t, name) == text
    });
}
fn assert_refused(e: &mut WorktreeEngine) {
    let batch = result(e, 0);
    let file = &batch.files[0];
    assert_eq!(batch.end, End::Completed, "{batch:?}");
    assert!(
        matches!(file.decision, Decision::Stale | Decision::Unstable),
        "{batch:?}"
    );
    assert!(file.states.is_empty(), "{batch:?}");
    assert!(!e.status().files[0].current);
}

/// It read 1 and passes, but the file says 2 before the run ends.
#[test]
fn the_hidden_file_changes_after_it_was_read() {
    let t = gated();
    let mut e = start(&t);
    until_said(&mut e, &t, "read", "1\n");
    t.write(HIDDEN, "value = 2\n");
    open(&t, "gate");
    assert_refused(&mut e);
    assert_stored(&mut e, Outcome::Fail);
    assert_eq!(said(&t, "read"), "1\n2\n");
    e.shutdown().unwrap();
}

/// The same, but a pass of the engine takes the edit while the test still runs.
#[test]
fn the_hidden_file_changes_and_a_revision_takes_it_during_the_run() {
    let t = gated();
    let mut e = start(&t);
    until_said(&mut e, &t, "read", "1\n");
    let before = e.ledger().number();
    t.write(HIDDEN, "value = 2\n");
    e.reconcile();
    until(|| {
        assert!(pump(&mut e, 0).is_none(), "{:?}", e.status());
        e.ledger().number() > before
    });
    open(&t, "gate");
    assert_refused(&mut e);
    assert_stored(&mut e, Outcome::Fail);
    e.shutdown().unwrap();
}

/// It passes with what it read, and then the file has its first bytes again.
#[test]
fn the_hidden_file_changes_before_it_is_read_and_comes_back() {
    let t = gated();
    t.write(HIDDEN, "value = 2\n");
    fs::write(t.0.join("door"), "").unwrap();
    let mut e = start(&t);
    until_said(&mut e, &t, "begun", "\n");
    t.write(HIDDEN, "value = 1\n");
    open(&t, "door");
    until_said(&mut e, &t, "read", "1\n");
    t.write(HIDDEN, "value = 2\n");
    open(&t, "gate");
    assert_refused(&mut e);
    assert_stored(&mut e, Outcome::Fail);
    assert_eq!(said(&t, "read"), "1\n2\n");
    e.shutdown().unwrap();
}

/// Another worktree's run names the hidden file while this one runs. The key
/// then holds the file, but the run began before.
#[test]
fn a_peer_names_the_hidden_file_during_the_run() {
    for moved in [true, false] {
        let t = gated();
        open(&t, "gate");
        let mut e = start(&t);
        let walk = inventory_paths(&mut e, "test_sample.py");
        let observed = python_kit::learned(&mut e, true, &walk.file);
        e.shutdown().unwrap();
        open(&t, "read");
        fs::write(t.0.join("gate"), "").unwrap();

        let mut e = start(&t);
        until_said(&mut e, &t, "read", "1\n");
        let sent = e.status().files[0].key.clone();
        if moved {
            t.write(HIDDEN, "value = 2\n");
        }
        assert!(e.merge_shared(Some(&observed), &[]).unwrap());
        until(|| {
            assert!(pump(&mut e, 0).is_none(), "{:?}", e.status());
            e.status().files[0].key != sent
        });
        open(&t, "gate");
        if moved {
            assert_refused(&mut e);
            assert_stored(&mut e, Outcome::Fail);
        } else {
            assert_stored(&mut e, Outcome::Pass);
        }
        e.shutdown().unwrap();
    }
}

/// The first run does not come to the computed import. A later one does.
#[test]
fn a_later_run_is_the_first_to_reach_the_import() {
    let t = project("test_sample.py");
    t.write("flag.py", "on = False\n");
    t.write("test_sample.py", "import importlib\nimport flag\ndef test_sample():\n    name = 'hidden'\n    if flag.on:\n        assert importlib.import_module(name).value == 1\n");
    let mut e = start(&t);
    assert_stored(&mut e, Outcome::Pass);
    t.write("flag.py", "on = True\n");
    e.reconcile();
    assert_stored(&mut e, Outcome::Pass);
    t.write(HIDDEN, "value = 2\n");
    e.reconcile();
    assert_stored(&mut e, Outcome::Fail);
    t.write("flag.py", "on = False\n");
    e.reconcile();
    assert_stored(&mut e, Outcome::Pass);
    e.shutdown().unwrap();
}

/// The names come from a folder. Each file that was loaded is an input.
#[test]
fn names_from_a_folder_hold_the_files_that_were_loaded() {
    let t = project("test_sample.py");
    fs::create_dir(t.0.join("repo/plugins")).unwrap();
    t.write("plugins/a.py", "value = 1\n");
    t.write("test_sample.py", FOLDER);
    let mut e = start(&t);
    assert_stored(&mut e, Outcome::Pass);
    t.write("plugins/a.py", "value = 2\n");
    e.reconcile();
    assert_stored(&mut e, Outcome::Fail);
    t.write("plugins/a.py", "value = 1 # again\n");
    e.reconcile();
    assert_stored(&mut e, Outcome::Pass);
    e.shutdown().unwrap();
}
const FOLDER: &str = "import importlib, os
def test_sample():
    for f in sorted(os.listdir('plugins')):
        if f.endswith('.py'):
            assert importlib.import_module('plugins.' + f[:-3]).value == 1
";

/// Known limits, the same in the stable (0.1.812, `verified by experiment`): a
/// run does not say which folders and data files it read, nor which import it
/// tried in vain. So the pass stands after these edits, though a new run would
/// fail. A change that makes one of them run again is an improvement.
#[test]
fn what_a_run_does_not_say_it_read_keeps_the_pass() {
    let tried = "import importlib
def test_sample():
    name = 'late'
    try: value = importlib.import_module(name).value
    except (ImportError, SyntaxError): value = 1
    assert value == 1
";
    let data = "import importlib
def test_sample():
    with open('which.txt') as f: name = f.read()
    assert importlib.import_module(name).value == 1
";
    let bad = "value = 2\n";
    for (test, before, path, after) in [
        (FOLDER, "", "plugins/late.py", bad),
        (tried, "", "late.py", bad),
        (tried, "value = (\n", "late.py", bad),
        (data, "hidden", "which.txt", "other"),
    ] {
        let t = project("test_sample.py");
        fs::create_dir(t.0.join("repo/plugins")).unwrap();
        t.write("other.py", bad);
        t.write("test_sample.py", test);
        if !before.is_empty() {
            t.write(path, before);
        }
        let mut e = start(&t);
        let pass = assert_stored(&mut e, Outcome::Pass);
        let revision = e.ledger().number();
        t.write(path, after);
        e.reconcile();
        until(|| {
            assert!(pump(&mut e, 0).is_none(), "{path} ran again");
            e.ledger().number() > revision && e.status().ready
        });
        let row = &e.status().files[0];
        assert!(row.current && row.key == pass.files[0].key, "{path}");
        e.shutdown().unwrap();
    }
}

/// The name comes from a variable that the project lists, so it is in the key.
#[test]
fn a_name_from_a_listed_variable_runs_again_when_it_changes() {
    let t = project("test_sample.py");
    t.write("other.py", "value = 2\n");
    let config = CONFIG.replace(
        r#"["test_*.py"]"#,
        r#"["test_*.py"],"env":{"WHICH":"hidden"}"#,
    );
    t.write("squeal.config.json", &config);
    t.write("test_sample.py", "import importlib, os\ndef test_sample():\n    assert importlib.import_module(os.environ['WHICH']).value == 1\n");
    let mut e = start(&t);
    let pass = assert_stored(&mut e, Outcome::Pass);
    let config = config.replace(r#""WHICH":"hidden""#, r#""WHICH":"other""#);
    t.write("squeal.config.json", &config);
    e.reconcile();
    let fail = assert_stored(&mut e, Outcome::Fail);
    assert_ne!(fail.files[0].key, pass.files[0].key);
    e.shutdown().unwrap();
}

/// Pytest in a container has the same graph, and its runs say what they load.
#[test]
fn in_a_container_a_computed_import_and_a_syntax_error_have_results() {
    let t = project("loader.py");
    let reg = container::docker(&t);
    container::allow(&t, true);
    t.write("squeal.config.json",r#"{"pytest":[{"name":"py","include":["test_sample.py"],"python":".venv/bin/python","container":"backend"}],"containers":{"backend":{"image":"demo","keyMode":"image-id"}},"baseline":{"onStart":"lookup-then-run-missing"},"env":{"allowlist":["PATH"]}}"#);
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    let pass = assert_stored(&mut e, Outcome::Pass);
    assert!(pass.files[0].remote.is_some());
    assert_note(&e, Some("loader.py:4: dynamic import_module"));
    t.write(HIDDEN, "value = 2\n");
    e.reconcile();
    assert_stored(&mut e, Outcome::Fail);
    let loader = fs::read_to_string(t.0.join("repo/loader.py")).unwrap();
    t.write("loader.py", "value = (\n");
    e.reconcile();
    assert_stored(&mut e, Outcome::Fail);
    assert_note(&e, Some("loader.py:1: does not parse"));
    t.write("loader.py", &loader);
    t.write(HIDDEN, "value = 1\n");
    e.reconcile();
    assert_stored(&mut e, Outcome::Pass);
    e.shutdown().unwrap();
}
