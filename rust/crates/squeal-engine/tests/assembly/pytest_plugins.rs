//! 032-1178. Stable 0.1.812 (run 52688425077) lists a computed declaration,
//! notes its location as incomplete, and keys the pass on the imported plugin.
//! Editing it changes the verdict. Missing plugins and exceptions are pytest
//! errors without a current result, not a failure to list the project.
use super::native::registration;
use super::*;

const FILE: &str = "tests/test_number.py";
const GOOD: &str = "import pytest\n@pytest.fixture\ndef number(): return 42\n";
const BAD: &str = "import pytest\n@pytest.fixture\ndef number(): return 13\n";
const COMPUTED: &str = "def make(): return ['plug']\npytest_plugins = make()\n";

/// Use the locked real pytest. The offline stand-in doesn't load pytest_plugins.
fn project(venv: bool, conf: &str, source: &str) -> Scratch {
    let t = Scratch::new("plugins");
    let root = t.0.join("repo");
    let env = root.join(".venv");
    if venv {
        let python = Command::new("uv")
            .args(["python", "find", "3.13"])
            .output()
            .unwrap();
        assert!(python.status.success());
        assert!(
            Command::new(std::str::from_utf8(&python.stdout).unwrap().trim())
                .args(["-m", "venv", "--without-pip"])
                .arg(&env)
                .status()
                .unwrap()
                .success()
        );
    }
    assert!(
        Command::new("uv")
            .args(["sync", "--locked", "--python", "3.13"])
            .current_dir(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../test/keys/validity/python"
            ))
            .env("UV_PROJECT_ENVIRONMENT", &env)
            .status()
            .unwrap()
            .success()
    );
    fs::create_dir(root.join("tests")).unwrap();
    t.write(".gitignore", ".venv/\n__pycache__/\n.pytest_cache/\n");
    t.write("squeal.config.json", r#"{"pytest":[{"name":"py","include":["tests/test_*.py"]}],"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    t.write(conf, source);
    t.write(FILE, "def test_one(number): assert number == 42\n");
    t
}

fn start(t: &Scratch) -> WorktreeEngine {
    let mut e = WorktreeEngine::start(registration(t), Seed::default(), 0).unwrap();
    native::inventory(&mut e, |_| {});
    assert_eq!(e.control().failed_runners, 0, "{:?}", e.status());
    assert_eq!(e.status().files[0].file.path, FILE);
    e
}

fn verdict(e: &mut WorktreeEngine, outcome: Outcome) -> String {
    until(|| {
        let Some(batch) = pump(e, 0) else {
            return false;
        };
        let file = &batch.files[0];
        if file.decision == Decision::Stale {
            return false;
        }
        assert_eq!(file.decision, Decision::Accepted, "{batch:?}");
        assert_eq!(file.states[0].outcome, outcome, "{batch:?}");
        true
    });
    e.status().files[0].key.clone()
}

fn unavailable(e: &mut WorktreeEngine, why: &str) {
    let batch = result(e, 0);
    let file = &batch.files[0];
    assert_eq!(file.decision, Decision::Unknown, "{batch:?}");
    assert!(file.states.iter().all(|s| s.outcome == Outcome::Unknown));
    assert!(
        batch
            .failure
            .as_ref()
            .is_some_and(|s| s.to_string_lossy().contains(why)),
        "{batch:?}"
    );
    assert!(!e.status().files[0].current);
}

#[test]
#[ignore = "requires uv and Python 3.13"]
fn nested_conftest_learns_the_plugin_and_withdraws_its_pass() {
    let t = project(true, "tests/conftest.py", COMPUTED);
    t.write("plug.py", GOOD);
    let mut e = start(&t);
    let key = verdict(&mut e, Outcome::Pass);
    t.write("plug.py", BAD);
    e.reconcile();
    assert_ne!(key, verdict(&mut e, Outcome::Fail));
    assert_eq!(
        e.take_remarks(),
        [concat!(
            "pytest project \"py\": 1 test file(s) with an incomplete static closure, ",
            "keyed by what their runs import: tests/test_number.py (tests/conftest.py:2: computed pytest_plugins)"
        )]
    );
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires uv and Python 3.13"]
fn a_parent_plugin_disappears_and_returns() {
    let t = project(
        false,
        "conftest.py",
        "names = ['plug']\npytest_plugins = names\n",
    );
    t.write("plug.py", GOOD);
    let mut e = start(&t);
    let key = verdict(&mut e, Outcome::Pass);
    fs::remove_file(t.0.join("repo/plug.py")).unwrap();
    e.reconcile();
    unavailable(&mut e, "plug");
    assert_ne!(e.status().files[0].key, key);
    t.write("plug.py", BAD);
    e.reconcile();
    verdict(&mut e, Outcome::Fail);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires uv and Python 3.13"]
fn raising_in_a_computed_declaration_is_pytests_error() {
    let t = project(
        false,
        "conftest.py",
        "def make(): raise ValueError('bad-plugin')\npytest_plugins = make()\n",
    );
    let mut e = start(&t);
    unavailable(&mut e, "bad-plugin");
    e.shutdown().unwrap();
}

/// The environment fingerprint sees the distribution, not edits to a module
/// within the same install. Neither edit changes any conftest or test source.
#[test]
#[ignore = "requires uv and Python 3.13"]
fn an_installed_plugin_edited_in_place_withdraws_its_pass() {
    let t = project(false, "conftest.py", COMPUTED);
    // A child conftest replaces its parent in sys.modules, not in pytest.
    t.write("tests/conftest.py", "");
    let plugin = python::site(&t).join("plug.py");
    fs::write(&plugin, GOOD).unwrap();
    let mut e = start(&t);
    let key = verdict(&mut e, Outcome::Pass);
    let mtime = fs::metadata(&plugin).unwrap().modified().unwrap();
    fs::write(&plugin, BAD).unwrap();
    fs::File::open(&plugin)
        .unwrap()
        .set_modified(mtime)
        .unwrap();
    e.reconcile();
    assert_ne!(key, verdict(&mut e, Outcome::Fail));
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires uv and Python 3.13"]
fn a_new_local_module_shadows_the_installed_plugin() {
    let t = project(
        true,
        "tests/conftest.py",
        "pytest_plugins = ['plug'] + []\n",
    );
    fs::write(python::site(&t).join("plug.py"), GOOD).unwrap();
    let mut e = start(&t);
    let key = verdict(&mut e, Outcome::Pass);
    t.write("plug.py", BAD);
    e.reconcile();
    assert_ne!(key, verdict(&mut e, Outcome::Fail));
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires uv and Python 3.13"]
fn a_literal_declaration_keeps_its_static_key() {
    let t = project(false, "conftest.py", "pytest_plugins = ['plug']\n");
    fs::write(python::site(&t).join("plug.py"), GOOD).unwrap();
    let mut e = start(&t);
    let original = e.status().files[0].key.clone();
    assert_eq!(verdict(&mut e, Outcome::Pass), original);
    assert!(e.take_remarks().is_empty());
    e.shutdown().unwrap();
}
