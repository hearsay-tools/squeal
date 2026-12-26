//! The same for pytest, here and in a container, which take a stored result
//! since 032-736. An import is one: it counts where the install is the same.
use super::super::pruned::python::{Scratch, config, docker};
use super::*;

const TEST: &str = "def test_works():\n    assert True\n";

/// The environment is not in Git. `extra`: a module that only this one has.
fn install(r: &Repo, container: bool, extra: bool) {
    let t = Scratch(r.home.clone());
    t.python();
    if extra {
        fs::write(t.site().join("extra.py"), "").unwrap();
    }
    let start = r#","baseline":{"onStart":"lookup-only"}"#;
    let text = config(&["x"], container, start);
    fs::write(r.root.join("squeal.config.json"), text).unwrap();
    docker(&r.home, &[&r.root]);
}

fn imported(container: bool) {
    let from = Repo::new();
    fs::remove_file(from.root.join("x.test.mjs")).unwrap();
    fs::write(from.root.join("test_x.py"), TEST).unwrap();
    install(&from, container, false);
    from.git(&["add", "-A"]);
    from.git(&["commit", "-qm", "tests"]);
    let mut child = from.start();
    from.run(&["run", "--all", "--wait"], 0);
    from.stop();
    assert!(child.wait().unwrap().success());
    let file = from.home.join("results.json.gz");
    from.run(&["export", "--out", file.to_str().unwrap()], 0);

    for other in [false, true] {
        let r = clone(&from.root);
        install(&r, container, other);
        r.run(&["import", file.to_str().unwrap()], 0);
        let mut child = r.start();
        if other {
            r.has_none("another install");
        } else {
            r.run(&["run", "--all", "--wait"], 0);
            let origin = "SELECT count(*) FROM known_states WHERE origin_worktree GLOB 'import:*'";
            assert!(r.count(origin) > 0);
            assert_eq!(r.count(RUNS), 0);
        }
        r.stop();
        assert!(child.wait().unwrap().success());
    }
}

#[test]
fn an_import_of_pytest_counts_where_the_install_is_the_same() {
    imported(false);
}

#[test]
fn an_import_of_pytest_in_a_container_counts_where_the_install_is_the_same() {
    imported(true);
}
