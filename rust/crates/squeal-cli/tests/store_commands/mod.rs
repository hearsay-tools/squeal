//! Isolated stores built from the same frozen SQL the TypeScript contracts check.
use std::{fs, path::Path, process::Command};
use tempfile::{TempDir, tempdir};

fn run(root: &Path, args: &[&str], code: i32) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_squeal"))
        .current_dir(root)
        .env_clear()
        .env("HOME", root)
        .env("SQUEAL_TEST_NOW_MS", "5000")
        .args(args)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(code), "{args:?}: {output:?}");
    if code == 2 {
        assert!(output.stdout.is_empty());
        String::from_utf8(output.stderr).unwrap()
    } else {
        assert!(output.stderr.is_empty(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    }
}
fn json(root: &Path, args: &[&str], code: i32) -> squeal_json::Value {
    let mut args = args.to_vec();
    args.push("--json");
    squeal_json::parse(&run(root, &args, code)).unwrap()
}
fn fixture() -> TempDir {
    let root = tempdir().unwrap();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let result = Command::new("python3")
        .arg("-I")
        .arg(dir.join("tests/store_commands/fixture.py"))
        .arg(dir.join("../../../test/contracts/store/schema.sql"))
        .current_dir(root.path())
        .env("HOME", root.path())
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    root
}
#[test]
fn paths_include_unjudged_counts_but_never_show_obsolete_functions() {
    let dir = fixture();
    let root = dir.path();
    let report = json(&root.join("src"), &["code", "."], 0);
    assert_eq!(report["paths"][0], "src");
    let functions = report["functions"].as_array().unwrap();
    assert_eq!(functions.len(), 2);
    assert_eq!(functions[0]["outcome"], "pass");
    assert_eq!(functions[1]["outcome"], "pending");
    assert!(functions[1]["changedAt"].is_null());
    assert_eq!(report["files"][0]["reason"], "not-counted");
    fs::write(root.join("src/a.ts"), "edit").unwrap();
    let report = json(root, &["code", "src/a.ts"], 0);
    assert!(report["functions"].as_array().unwrap().is_empty());
    assert_eq!(report["files"][0]["reason"], "pending");
    assert_eq!(report["files"][0]["revision"], 2);
    assert_eq!(report["files"][0]["size"], 4);
    assert!(run(root, &["code", "src"], 0).contains("pending: changed since revision 2"));
    assert!(run(root, &["code", ".."], 1).contains("outside the worktree"));
    assert!(run(root, &["code", "--base", "main"], 2).contains("not in this build"));
}
#[test]
fn lint_compares_disk_after_reading_and_keeps_findings_as_provenance() {
    let dir = fixture();
    let root = dir.path();
    let db = root.join(".git/squeal/lint.sqlite");
    let before = fs::read(&db).unwrap();
    assert!(run(root, &["lint", "src"], 0).contains("Bad spacing"));
    let changed = json(root, &["lint", "--changed"], 0);
    assert_eq!(changed["since"], "oldest");
    assert_eq!(changed["entries"][0]["findings"], 1);
    fs::write(root.join("src/a.ts"), "other").unwrap();
    let report = json(root, &["lint", "src"], 0);
    assert_eq!(report["pending"], 1);
    assert_eq!(report["files"][0]["findings"][0]["rule"], "style");
    assert!(run(root, &["lint", "--changed"], 0).contains("now pending: changed on disk"));
    assert!(run(root, &["lint", "--bad"], 2).contains("Usage: squeal lint"));
    assert_eq!(before, fs::read(db).unwrap());
}
