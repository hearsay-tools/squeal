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
    install(false);
}
#[test]
fn install_moves_after_fresh_environment_read() {
    install(true);
}
fn install(late: bool) {
    use std::os::unix::fs::PermissionsExt;
    let (_tmp, s) = fixture();
    fs::write(s.root.join("squeal.config.json"),r#"{"pytest":[{"name":"py","include":["test_sample.py"]}],"baseline":{"onStart":"lookup-then-run-missing"},"testCommand":{"denyWhenCurrent":true}}"#).unwrap();
    let out = Command::new(s.root.join(".venv/bin/python"))
        .args([
            "-c",
            "import sysconfig;print(sysconfig.get_path('purelib'))",
        ])
        .output()
        .unwrap();
    let site = PathBuf::from(std::str::from_utf8(&out.stdout).unwrap().trim());
    // Arm an interpreter shim only after settlement. Its graph invocation
    // follows the venv read used by Fresh, before the final comparison.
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
        echo '# install changed' > "$dest"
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
        fs::write(&arm, format!("{}\n", site.join("extra.pth").display())).unwrap();
    } else {
        fs::write(site.join("extra.pth"), "# install changed\n").unwrap();
    }
    assert!(matches!(before(&d, &id, "pth", &g), Answer::Silent));
    assert!(site.join("extra.pth").exists());
    assert_ne!(pass, settled(&d, &id, 0));
    assert!(matches!(before(&d, &id, "pth", &g), Answer::Deny(_)));
    d.shutdown();
}
