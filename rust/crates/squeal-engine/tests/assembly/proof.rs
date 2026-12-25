use super::*;
use crate::python::site;

fn addition(name: &str, body: &str) {
    let t = Scratch::new("proof");
    python(&t);
    if name != "conftest.py" {
        t.write(
            "test_sample.py",
            "import colorsys\ndef test_sample(): assert hasattr(colorsys, 'rgb_to_hsv')\n",
        );
    }
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    let pass = result(&mut e, 0);
    assert_eq!(pass.files[0].states[0].outcome, Outcome::Pass);
    t.write(name, body);
    e.reconcile();
    inventory(&mut e, |_| {});
    assert_ne!(pass.files[0].key, e.status().files[0].key);
    assert!(!e.status().files[0].current);
    assert!(e.confirm_inputs(1234).unwrap()); // inventory valid, old result still withdrawn
    assert!(!e.status().files[0].current);
    let fail = result(&mut e, 0);
    assert_eq!(fail.files[0].decision, Decision::Accepted, "{fail:?}");
    assert!(
        fail.files[0]
            .states
            .iter()
            .any(|s| s.outcome == Outcome::Fail),
        "{fail:?}"
    );
    e.shutdown().unwrap();
}
#[test]
fn added_conftest() {
    addition(
        "conftest.py",
        "import pytest\n@pytest.fixture(autouse=True)\ndef broken(): assert False\n",
    );
}
#[test]
fn added_shadow() {
    addition("colorsys.py", "# shadows stdlib\n");
}

#[test]
fn tracks_package_ancestors_and_project_plugin_imports_before_dispatch() {
    let t = Scratch::new("plugins");
    python(&t);
    fs::create_dir_all(t.0.join("repo/tests/pkg")).unwrap();
    t.write(
        "pytest.ini",
        "[pytest]\naddopts = -p hooks\npythonpath = src\n",
    );
    t.write("hooks.py", "from lib import child\n");
    t.write("tests/pkg/test_x.py", "import pkg.mod\n");
    t.write(
        "squeal.config.json",
        r#"{"pytest":[{"name":"py","include":["tests/pkg/test_x.py"]}]}"#,
    );
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    until(|| {
        e.step(0, 1000).unwrap();
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        if let Some((token, write)) = e.pending() {
            if let Write::Inventory(index) = write {
                let project = index.projects["py"].walk_files(e.ledger()).unwrap();
                assert!(
                    project.iter().any(|p| p == "src/lib/child.py"),
                    "{project:?}"
                );
                let file = e.inventory_files().next().unwrap();
                let paths = index
                    .get(e.ledger(), &file)
                    .unwrap()
                    .closure_paths(e.ledger())
                    .unwrap();
                for name in [
                    "tests/__init__.py",
                    "tests/pkg/__init__.py",
                    "tests/conftest.py",
                    "tests/pkg/conftest.py",
                    "src/pkg/mod.py",
                ] {
                    assert!(paths.iter().any(|p| p == name), "missing {name}: {paths:?}");
                }
                return true;
            }
            e.ack(token).unwrap();
        }
        false
    });
    e.shutdown().unwrap();
}

fn install(t: &Scratch) -> PathBuf {
    let path = site(t).join("extra.pth");
    fs::write(&path, "# install changed\n").unwrap();
    path
}
#[test]
fn producer_venv_pass_withdrawn_through_revert_and_ack() {
    let t = Scratch::new("pth");
    python(&t);
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    result(&mut e, 0);
    assert!(e.confirm_inputs(1233).unwrap());
    let old = e.status_view().withdrawals();
    let path = install(&t);
    assert!(!e.confirm_inputs(1234).unwrap());
    assert!(e.pending_pass_changed());
    assert!(!e.status().files[0].current);
    fs::remove_file(path).unwrap();
    let (token, Write::Revision(stage)) = e.pending().unwrap() else {
        panic!()
    };
    assert_eq!(stage.number(), None);
    e.ack(token).unwrap();
    assert!(e.status_view().withdrawals() > old);
    assert!(!e.status().files[0].current);
    e.shutdown().unwrap();
}
#[test]
fn producer_venv_quiet_wake() {
    let t = Scratch::new("quiet-pth");
    python(&t);
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    let pass = result(&mut e, 0);
    assert!(e.quiet().unwrap());
    install(&t);
    let rerun = result(&mut e, 30_000);
    assert_eq!(rerun.revision, pass.revision);
    assert_ne!(rerun.files[0].key, pass.files[0].key);
    e.shutdown().unwrap();
}

#[test]
fn package_basedir_can_be_above_pytest_rootdir() {
    let t = Scratch::new("package-base");
    python(&t);
    fs::create_dir(t.0.join("repo/api")).unwrap();
    t.write("api/__init__.py", "");
    t.write("api/pytest.ini", "[pytest]\n");
    t.write("api/test_x.py", "import api.helper\n");
    t.write("squeal.config.json",r#"{"pytest":[{"name":"py","cwd":"api","python":"../.venv/bin/python","include":["test_x.py"]}]}"#);
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    until(|| {
        e.step(0, 1000).unwrap();
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        let Some((token, write)) = e.pending() else {
            return false;
        };
        if matches!(write, Write::Inventory(_)) {
            let inputs = e.inventory_inputs().unwrap();
            assert!(
                inputs.names.iter().any(|p| p == b"api/helper.py"),
                "{inputs:?}"
            );
            return true;
        }
        e.ack(token).unwrap();
        false
    });
    e.shutdown().unwrap();
}

#[test]
fn slot_shadow_withdraws_pass_at_second_inventory() {
    let t = Scratch::new("slot-path");
    python(&t);
    t.write("squeal.config.json",r#"{"pytest":[{"name":"py","include":["test_sample.py"],"env":{"PYTHONPATH":"src{slot}"},"slots":{"max":1}}],"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    fs::create_dir(t.0.join("repo/src1")).unwrap();
    t.write(
        "test_sample.py",
        "import colorsys\ndef test_sample(): assert hasattr(colorsys, 'rgb_to_hsv')\n",
    );
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    let pass = result(&mut e, 0);
    assert_eq!(pass.files[0].states[0].outcome, Outcome::Pass);
    t.write("src1/colorsys.py", "# shadow\n");
    e.reconcile();
    inventory(&mut e, |_| {});
    assert!(e.confirm_inputs(1234).unwrap());
    assert_ne!(pass.files[0].key, e.status().files[0].key);
    assert!(!e.status().files[0].current);
    let fail = result(&mut e, 0);
    assert_eq!(fail.files[0].decision, Decision::Accepted, "{fail:?}");
    assert!(
        fail.files[0]
            .states
            .iter()
            .any(|s| s.outcome == Outcome::Fail)
    );
    e.shutdown().unwrap();
}

#[path = "proof/computed.rs"]
mod computed;
#[path = "proof/graph.rs"]
mod graph;
#[path = "proof/stored.rs"]
mod stored;
#[path = "proof/unresolved.rs"]
mod unresolved;

#[test]
fn registration_rename_withdraws_pass_through_inventory_and_restores() {
    let t = Scratch::new("rename");
    python(&t);
    let entry = python::plugin(&t);
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    let pass = result(&mut e, 0);
    assert_eq!(pass.files[0].states[0].outcome, Outcome::Pass);
    fs::write(&entry, python::OTHER).unwrap();
    assert!(!e.confirm_inputs(1234).unwrap());
    inventory(&mut e, |_| {});
    assert!(e.confirm_inputs(1235).unwrap());
    assert!(!e.status().files[0].current);
    assert_ne!(e.status().files[0].key, pass.files[0].key);
    fs::write(entry, python::DEMO).unwrap();
    e.reconcile();
    inventory(&mut e, |_| {});
    assert_eq!(e.status().files[0].key, pass.files[0].key);
    assert!(e.status().files[0].current);
    e.shutdown().unwrap();
}

#[test]
fn local_selection_change_at_same_key_needs_fresh_settlement() {
    let t = Scratch::new("local-selection");
    python(&t);
    let path = site(&t).join("finder.py");
    fs::write(site(&t).join("extra.pth"), "import finder\n").unwrap();
    fs::write(&path, "# initial\n").unwrap();
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    let pass = result(&mut e, 0);
    fs::write(path, "# different selection evidence\n").unwrap();
    assert!(!e.confirm_inputs(1234).unwrap());
    inventory(&mut e, |_| {});
    assert!(e.confirm_inputs(1235).unwrap());
    assert_eq!(e.status().files[0].key, pass.files[0].key);
    assert!(!e.status().files[0].current);
    let fresh = result(&mut e, 0);
    assert_eq!(fresh.files[0].decision, Decision::Accepted);
    assert!(e.status().files[0].current);
    e.shutdown().unwrap();
}

#[test]
fn seed_without_local_selection_cannot_settle_pytest() {
    let t = Scratch::new("missing-selection");
    python(&t);
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    result(&mut e, 0);
    let file = e.status().files.remove(0);
    e.shutdown().unwrap();
    let seed = Seed {
        known: vec![(file.file, file.known.unwrap())],
        ..Seed::default()
    };
    let mut e = WorktreeEngine::start(registration(&t), seed, 0).unwrap();
    inventory(&mut e, |_| {});
    assert_eq!(e.status().files[0].key, file.key);
    assert!(!e.status().files[0].current);
    result(&mut e, 0);
    assert!(e.status().files[0].current);
    e.shutdown().unwrap();
}

#[test]
fn quiet_registration_rename() {
    quiet_switch(python::OTHER);
}

#[test]
fn quiet_rechecks_entry_points_even_when_site_listing_is_unchanged() {
    quiet_switch("[pytest11]\ndemo = hook_two\n");
}
fn quiet_switch(replacement: &str) {
    let t = Scratch::new("quiet-plugin");
    python(&t);
    let entry = python::plugin(&t);
    t.write(
        "hook_two.py",
        "import pytest\n@pytest.fixture(autouse=True)\ndef broken(): assert False\n",
    );
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    let pass = result(&mut e, 0);
    assert!(e.quiet().unwrap(), "{pass:?} {:?}", e.status());
    fs::write(entry, replacement).unwrap();
    let fail = result(&mut e, 30_000);
    assert_ne!(fail.files[0].key, pass.files[0].key);
    assert!(
        fail.files[0]
            .states
            .iter()
            .any(|s| s.outcome == Outcome::Fail)
    );
    e.shutdown().unwrap();
}
