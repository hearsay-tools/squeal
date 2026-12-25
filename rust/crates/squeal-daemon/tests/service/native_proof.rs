use super::*;

fn changed_input(edit: impl FnOnce(&Path)) {
    let (_tmp, s) = fixture();
    fs::write(s.root.join("squeal.config.json"),r#"{"pytest":[{"name":"py","include":["test_sample.py"]}],"baseline":{"onStart":"lookup-then-run-missing"},"testCommand":{"denyWhenCurrent":true}}"#).unwrap();
    fs::write(
        s.root.join("test_sample.py"),
        "import colorsys\ndef test_sample(): assert hasattr(colorsys,'rgb_to_hsv')\n",
    )
    .unwrap();
    let (d, id) = register_native(s);
    let pass = settled(&d, &id, 0);
    let g = consumer(&d, "proof");
    edit(&d.root);
    assert!(matches!(before(&d, &id, "proof", &g), Answer::Silent));
    assert_ne!(pass, settled(&d, &id, 1));
    d.shutdown();
}
#[test]
fn added_conftest() {
    changed_input(|root| {
        fs::write(
            root.join("conftest.py"),
            "import pytest\n@pytest.fixture(autouse=True)\ndef broken(): assert False\n",
        )
        .unwrap()
    });
}
#[test]
fn added_shadow() {
    changed_input(|root| fs::write(root.join("colorsys.py"), "# shadows stdlib\n").unwrap());
}

#[test]
fn ignored_install_change_cannot_spend_denial() {
    install(false, false);
}
#[test]
fn install_moves_after_fresh_environment_read() {
    install(true, false);
}
#[test]
fn late_entry_point_switch_leaves_denial_unspent() {
    install(true, true);
}
/// The control of the two above: a file that no key names asks for a new graph,
/// and on its own it leaves the result current.
#[test]
fn a_file_of_no_key_leaves_the_denial() {
    let (_tmp, s) = fixture();
    fs::write(s.root.join("squeal.config.json"),r#"{"pytest":[{"name":"py","include":["test_sample.py"]}],"baseline":{"onStart":"lookup-then-run-missing"},"testCommand":{"denyWhenCurrent":true}}"#).unwrap();
    python::site(&Scratch(s.home.clone()));
    let (d, id) = register_native(s);
    let pass = settled(&d, &id, 0);
    let g = consumer(&d, "notes");
    fs::write(d.root.join("notes.md"), "x").unwrap();
    assert!(matches!(before(&d, &id, "notes", &g), Answer::Deny(_)));
    assert_eq!(pass, settled(&d, &id, 0));
    d.shutdown();
}
fn install(late: bool, plugin: bool) {
    use std::os::unix::fs::PermissionsExt;
    let (_tmp, s) = fixture();
    fs::write(s.root.join("squeal.config.json"),r#"{"pytest":[{"name":"py","include":["test_sample.py"]}],"baseline":{"onStart":"lookup-then-run-missing"},"testCommand":{"denyWhenCurrent":true}}"#).unwrap();
    let site = python::site(&Scratch(s.home.clone()));
    let (destination, replacement) = if plugin {
        let dist = site.join("demo-1.dist-info");
        fs::create_dir(&dist).unwrap();
        fs::write(dist.join("METADATA"), "Name: demo\nVersion: 1\n").unwrap();
        fs::write(s.root.join("hook_one.py"), "").unwrap();
        fs::write(
            s.root.join("hook_two.py"),
            "import pytest\n@pytest.fixture(autouse=True)\ndef broken(): assert False\n",
        )
        .unwrap();
        let entry = dist.join("entry_points.txt");
        fs::write(&entry, "[pytest11]\ndemo = hook_one\n").unwrap();
        (entry, "[pytest11]\ndemo = hook_two\n")
    } else {
        (site.join("extra.pth"), "# install changed\n")
    };
    // Arm an interpreter shim only after settlement. Its graph invocation
    // follows the venv read used by Fresh, before the final comparison.
    // A graph is kept while no file changed (032-734), so one that no key
    // names changes too.
    let arm = s.home.join("arm");
    if late {
        let python = s.root.join(".venv/bin/python");
        fs::rename(&python, python.with_file_name("original")).unwrap();
        fs::write(
            &python,
            r#"#!/bin/sh
case "$4" in *squeal-graph*)
    if [ -f "$HOME/arm" ]; then
        read -r dest < "$HOME/arm"
        /bin/rm "$HOME/arm"
        /bin/cat "$HOME/replacement" > "$dest"
    fi;;
esac
exec "${0%/*}/original" "$@"
"#,
        )
        .unwrap();
        fs::set_permissions(&python, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let (d, id) = register_native(s);
    let pass = settled(&d, &id, 0);
    let g = consumer(&d, "pth");
    if late {
        fs::write(arm.with_file_name("replacement"), replacement).unwrap();
        fs::write(&arm, format!("{}\n", destination.display())).unwrap();
        fs::write(d.root.join("notes.md"), "x").unwrap();
    } else {
        fs::write(&destination, replacement).unwrap();
    }
    assert!(matches!(before(&d, &id, "pth", &g), Answer::Silent));
    assert_eq!(fs::read_to_string(destination).unwrap(), replacement);
    assert_ne!(pass, settled(&d, &id, i64::from(plugin)));
    assert!(matches!(before(&d, &id, "pth", &g), Answer::Deny(_)));
    d.shutdown();
}

#[test]
fn registration_rename_cannot_spend_denial() {
    denied_only_after_settlement(true);
}

#[test]
fn changed_finder_at_same_key_cannot_spend_denial() {
    denied_only_after_settlement(false);
}

/// The run whose result the only file has.
fn run(d: &Daemon, id: &str) -> squeal_json::Value {
    let request = Request::Status {
        root: d.root.clone(),
        registration: id.into(),
        files: true,
    };
    let run = call(d, request).unwrap()["files"][0]["known"]["runId"].clone();
    assert!(run.as_str().is_some());
    run
}

fn denied_only_after_settlement(rename: bool) {
    let (_tmp, s) = fixture();
    fs::write(s.root.join("squeal.config.json"),r#"{"pytest":[{"name":"py","include":["test_sample.py"]}],"baseline":{"onStart":"lookup-then-run-missing"},"testCommand":{"denyWhenCurrent":true}}"#).unwrap();
    let t = Scratch(s.home.clone());
    let (entry, original, changed) = if rename {
        (python::plugin(&t), python::DEMO, python::OTHER)
    } else {
        let site = python::site(&t);
        fs::write(site.join("extra.pth"), "import finder\n").unwrap();
        fs::write(site.join("finder.py"), "# initial\n").unwrap();
        t.write(
            "test_sample.py",
            "import os\ndef test_sample(): assert not os.getenv('FINDER_CHANGED')\n",
        );
        (
            site.join("finder.py"),
            "# initial\n",
            "import os; os.environ['FINDER_CHANGED']='yes'\n",
        )
    };
    let (d, id) = register_native(s);
    let pass = settled(&d, &id, 0);
    let first = run(&d, &id);
    let g = consumer(&d, "rename");
    fs::write(&entry, changed).unwrap();
    assert!(matches!(before(&d, &id, "rename", &g), Answer::Silent));
    assert_eq!(pass != settled(&d, &id, 1), rename);
    assert!(matches!(before(&d, &id, "rename", &g), Answer::Deny(_)));
    let g = consumer(&d, "restore");
    fs::write(entry, original).unwrap();
    match before(&d, &id, "restore", &g) {
        Answer::Silent => {}
        // The key says that this is the install of the first pass, which then
        // stands again without a run (032-736). The failure does not.
        Answer::Deny(text) if rename => {
            let text = text.to_string_lossy();
            assert!(text.contains("no known failures"), "{text}");
        }
        _ => panic!("a stored result of one of two installs at this key"),
    }
    assert_eq!(pass, settled(&d, &id, 0));
    assert_eq!(first == run(&d, &id), rename);
    d.shutdown();
}
