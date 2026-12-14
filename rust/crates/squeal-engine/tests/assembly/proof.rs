use super::*;

fn addition(name: &str, body: &str) {
    let t = Scratch::new("proof");
    python(&t);
    t.write(
        "test_sample.py",
        "import colorsys\ndef test_sample(): assert hasattr(colorsys, 'rgb_to_hsv')\n",
    );
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    let pass = result(&mut e, 0);
    assert_eq!(pass.files[0].states[0].outcome, Outcome::Pass);
    t.write(name, body);
    e.reconcile();
    inventory(&mut e, |_| {});
    assert_ne!(pass.files[0].key, e.status().files[0].key);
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
