//! Command parity on an isolated store, through the built binary.
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
use tempfile::{TempDir, tempdir};

fn run(root: &Path, args: &[&str], code: i32) -> Output {
    let result = Command::new(env!("CARGO_BIN_EXE_squeal"))
        .env_clear()
        .current_dir(root)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(code), "{args:?}: {result:?}");
    result
}
fn repo() -> TempDir {
    let dir = tempdir().unwrap();
    fs::create_dir_all(dir.path().join(".git/squeal")).unwrap();
    dir
}

#[test]
fn syntax_cut_paths_and_groups_are_checked_before_a_store_open() {
    let dir = repo();
    fs::write(
        dir.path().join("squeal.config.json"),
        r#"{"lint":{"enabled":true},"checks":[{"name":"style","lint":true,"at":"commit"}]}"#,
    )
    .unwrap();
    for arg in [
        "--nope",
        "--limit",
        "--limit=0",
        "--offset=1.5",
        "--offset=1e2",
        "--offset=+1",
        "--offset=9007199254740992",
        "--cut=:x",
        "--cut=x:",
        "--cut=.",
        "--cut=x:../outside",
        "--group=tests=soon",
        "--group=absent=edit",
        "--without-input= ",
    ] {
        let output = run(dir.path(), &["impact", arg], 2);
        assert!(output.stdout.is_empty());
        let err = String::from_utf8(output.stderr).unwrap();
        assert!(
            err.ends_with(&format!("\n\nUsage: {}\n", squeal_impact::USAGE)),
            "{err}"
        );
    }
    let lint = run(dir.path(), &["impact", "--group", "style=edit"], 2);
    assert!(
        String::from_utf8(lint.stderr)
            .unwrap()
            .contains("is a lint group")
    );
    let missing = run(dir.path(), &["impact", "--json"], 1);
    assert_eq!(
        squeal_json::parse(&String::from_utf8(missing.stdout).unwrap()).unwrap()["reason"],
        "no-store"
    );
    assert!(!dir.path().join(".git/squeal/store.sqlite").exists());
}

#[test]
fn non_utf8_arguments_are_refused_without_panicking() {
    use std::os::unix::ffi::OsStrExt;
    for cmd in ["impact", "reach"] {
        let out = Command::new(env!("CARGO_BIN_EXE_squeal"))
            .arg(cmd)
            .arg(std::ffi::OsStr::from_bytes(b"src/\xff"))
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
    }
}

// The binary has no SQLite writer dependency. Use the Python standard
// library for this fixture only. Goldens beside it are stdout captured from
// the TypeScript bundle for the exact argument vectors below.
fn seeded(mode: &str) -> TempDir {
    let root = repo();
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let result = Command::new("python3")
        .arg("-I")
        .arg(crate_dir.join("tests/impact/fixture.py"))
        .arg(crate_dir.join("../../../test/contracts/store/schema.sql"))
        .arg(mode)
        .current_dir(root.path())
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    root
}

#[test]
fn ranked_json_and_alias_are_byte_identical_and_leave_both_stores_alone() {
    let dir = seeded("full");
    let bytes = || {
        ["store.sqlite", "code.sqlite"]
            .map(|name| fs::read(dir.path().join(".git/squeal").join(name)).unwrap())
    };
    let before = bytes();
    for cmd in ["impact", "reach"] {
        let output = run(
            dir.path(),
            &[cmd, "--json", "--limit=1", "--offset", "1"],
            0,
        );
        assert_eq!(
            String::from_utf8(output.stdout).unwrap(),
            include_str!("ranked.json")
        );
        assert!(output.stderr.is_empty());
    }
    assert_eq!(before, bytes());
}

#[test]
fn manual_fallback_and_combined_flags_from_subdirectory() {
    let dir = seeded("full");
    let result = run(
        &dir.path().join("src"),
        &[
            "impact",
            "--cut=index.ts",
            "--without-input",
            "*.json",
            "--group",
            "nightly=edit",
        ],
        0,
    );
    assert_eq!(
        String::from_utf8(result.stdout).unwrap(),
        include_str!("simulation.txt")
    );
    assert!(result.stderr.is_empty());
    let outside = run(dir.path(), &["impact", "../other", "--json"], 1);
    let value = squeal_json::parse(&String::from_utf8(outside.stdout).unwrap()).unwrap();
    assert_eq!(value["v"], 1);
    assert_eq!(
        value["message"].as_str().unwrap(),
        format!(
            "\"../other\" is outside the worktree {}",
            dir.path().canonicalize().unwrap().display()
        )
    );
}

#[test]
fn named_page_and_deprecation_only_in_text() {
    let dir = seeded("full");
    for cmd in ["impact", "reach"] {
        let result = run(dir.path(), &[cmd, "src", "--limit", "1"], 0);
        assert_eq!(
            String::from_utf8(result.stdout).unwrap(),
            include_str!("named.txt")
        );
        let notice = if cmd == "impact" {
            ""
        } else {
            "squeal reach is deprecated: use squeal impact, which gives the same answer.\n"
        };
        assert_eq!(result.stderr, notice.as_bytes());
    }
    let help = run(dir.path(), &["reach", "--help"], 0);
    assert_eq!(help.stdout, run(dir.path(), &["impact", "-h"], 0).stdout);
    assert!(help.stdout.starts_with(b"Usage:\n  squeal impact "));
    assert!(help.stderr.is_empty());
}

#[test]
fn a_store_without_a_listing_proposes_start_and_creates_nothing() {
    let dir = seeded("empty");
    let output = run(dir.path(), &["impact"], 0);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        concat!(
            "Impact: no daemon has listed this worktree's test files yet, so Squeal cannot tell what an edit re-runs.\n",
            "Proposal: squeal start lists them and looks up the results stored for their inputs, in any worktree of this repository, and runs no test. squeal impact then answers, or names what is still missing. squeal impact starts nothing.\n"
        )
    );
    assert!(!dir.path().join(".git/squeal/code.sqlite").exists());
}

fn index_cut(root: &Path) -> squeal_json::Value {
    let output = run(root, &["impact", "--json"], 0);
    let report = squeal_json::parse(&String::from_utf8(output.stdout).unwrap()).unwrap();
    assert_eq!(report["v"], 3);
    report["cuts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|cut| cut["kind"] == "import-node" && cut["from"] == "src/index.ts")
        .unwrap()
        .clone()
}

#[test]
fn unfinished_walk_is_unreadable_before_json_parsing() {
    for mode in ["unfinished-walk", "truncated-walk"] {
        let dir = seeded(mode);
        let output = run(dir.path(), &["impact", "--json"], 1);
        let report = squeal_json::parse(&String::from_utf8(output.stdout).unwrap()).unwrap();
        assert_eq!(report["reason"], "store-unreadable");
        assert_eq!(
            report["message"],
            "status unavailable, store unreadable: Error: unexpected end of file"
        );
    }
}

#[test]
fn unfinished_record_cannot_prove_a_call() {
    let dir = seeded("unfinished-record");
    let cut = index_cut(dir.path());
    assert_eq!(
        cut["byCoverage"]["noRecord"],
        squeal_json::Value::Real(1.125)
    );
    assert_eq!(cut["byCoverage"]["called"], 0);
}

#[test]
fn ranked_node_reports_facades_with_value_dependencies() {
    let dir = seeded("full");
    for (source, expected) in [
        ("export * from './x.js'; export type T = number;", true),
        ("import './x.js'; export interface Y {}", true),
        ("export {type T} from './x.js';", true),
        ("export type {T} from './x.js';", false),
        ("import './x.js'; export const x = 1;", false),
    ] {
        fs::write(dir.path().join("src/index.ts"), source).unwrap();
        let cut = index_cut(dir.path());
        assert_eq!(cut["savedEditSeconds"], squeal_json::Value::Real(1.125));
        assert_eq!(
            cut["barrel"],
            squeal_json::Value::Bool(expected),
            "{source}"
        );
    }
}

#[test]
fn alias_keeps_escaped_closure_name_without_a_code_store() {
    let dir = seeded("surrogate");
    let alias = || run(dir.path(), &["reach", "--json"], 0);
    let absent = alias();
    let report = squeal_json::parse(&String::from_utf8(absent.stdout).unwrap()).unwrap();
    assert_eq!(report["absent"], 1);
    let test = report["testFiles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["path"] == "a.ts")
        .unwrap();
    assert_eq!(test["sources"], 4);
    // Node's filesystem probe encodes an unpaired surrogate as U+FFFD, but
    // the path in the v3 report must retain the original UTF-16 code unit.
    fs::write(dir.path().join("a�.js"), "").unwrap();
    let present = alias();
    assert!(present.stderr.is_empty());
    assert!(
        String::from_utf8(present.stdout)
            .unwrap()
            .contains(r#""path": "a\ud800.js""#)
    );
    let text = run(dir.path(), &["impact", "."], 0);
    assert!(
        String::from_utf8(text.stdout)
            .unwrap()
            .contains("a�.js: re-runs")
    );
}

mod counts;
