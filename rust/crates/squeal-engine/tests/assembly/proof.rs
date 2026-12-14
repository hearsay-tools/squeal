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

#[test]
fn dynamic_import_only_marks_its_own_closure_incomplete() {
    let t = Scratch::new("dynamic");
    python(&t);
    t.write("squeal.config.json",r#"{"pytest":[{"name":"py","include":["test_*.py"],"batchSize":1}],"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    t.write("test_dynamic.py", "import importlib\ndef test_sample():\n    name = 'os'\n    importlib.import_module(name)\n");
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    inventory(&mut e, |_| {});
    assert_eq!(e.status().files.len(), 2);
    until(|| {
        pump(&mut e, 0);
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        e.status()
            .files
            .iter()
            .any(|f| f.file.path == "test_sample.py" && f.current)
    });
    let status = e.status();
    let dynamic = status
        .files
        .iter()
        .find(|f| f.file.path == "test_dynamic.py")
        .unwrap();
    assert!(!dynamic.current);
    for row in e.status_view().file_details() {
        if row.file.path == "test_dynamic.py" {
            assert_eq!(
                row.incomplete,
                Some("test_dynamic.py:4: dynamic import_module")
            );
            assert!(!row.keyed);
        } else {
            assert_eq!(row.incomplete, None);
            assert!(row.keyed && row.file.current);
        }
    }
    e.shutdown().unwrap();
}

#[test]
fn graph_includes_later_slot_plugin_and_import_candidates() {
    let t = Scratch::new("slot-plugins");
    python(&t);
    t.write("squeal.config.json", r#"{"pytest":[{"name":"py","include":["test_sample.py"],"env":{"PYTHONPATH":"src{slot}","PYTEST_PLUGINS":"plugin{slot0}"},"slots":{"max":3}}]}"#);
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    until(|| {
        e.step(0, 1000).unwrap();
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        let Some((token, write)) = e.pending() else {
            return false;
        };
        if matches!(write, Write::Inventory(_)) {
            let inputs = e.inventory_inputs().unwrap();
            for path in ["src2/shutil.py", "src3/plugin2.py"] {
                assert!(
                    inputs.names.iter().any(|p| p == path.as_bytes()),
                    "{path}: {inputs:?}"
                );
            }
            return true;
        }
        e.ack(token).unwrap();
        false
    });
    e.shutdown().unwrap();
}

#[test]
fn quiet_rechecks_entry_points_even_when_site_listing_is_unchanged() {
    let t = Scratch::new("quiet-plugin");
    python(&t);
    t.write("hook_one.py", "");
    t.write(
        "hook_two.py",
        "import pytest\n@pytest.fixture(autouse=True)\ndef broken(): assert False\n",
    );
    let dist = site(&t).join("demo-1.dist-info");
    fs::create_dir(&dist).unwrap();
    fs::write(dist.join("METADATA"), "Name: demo\nVersion: 1\n").unwrap();
    let entry = dist.join("entry_points.txt");
    fs::write(&entry, "[pytest11]\ndemo = hook_one\n").unwrap();
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    let pass = result(&mut e, 0);
    assert!(e.quiet().unwrap(), "{pass:?} {:?}", e.status());
    fs::write(entry, "[pytest11]\ndemo = hook_two\n").unwrap();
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
