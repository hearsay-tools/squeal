//! Spec 032 D1 and D10: `squeal --version` prints the repository's `package.json` version, the
//! line `node plugins/claude-code/dist/cli/squeal.mjs --version` prints.

use std::fs;
use std::process::Command;

#[test]
fn the_binary_prints_the_package_version() {
    let package = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../package.json");
    let squeal_json::Value::Object(package) =
        squeal_json::parse(&fs::read_to_string(package).unwrap()).unwrap()
    else {
        panic!("package.json is no object");
    };
    let Some(squeal_json::Value::String(version)) = package.get("version") else {
        panic!("package.json has no version");
    };
    let output = Command::new(env!("CARGO_BIN_EXE_squeal"))
        .arg("--version")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("{version}\n")
    );
    assert!(output.stderr.is_empty());
}

// Exercise main, not just its argument parser: the scratch hook used to bypass it.
#[test]
fn the_binary_rejects_the_development_hook() {
    let output = Command::new(env!("CARGO_BIN_EXE_squeal"))
        .args(["hook", "--scratch", "/missing", "codex", "session-start"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("this build answers only")
    );
}
