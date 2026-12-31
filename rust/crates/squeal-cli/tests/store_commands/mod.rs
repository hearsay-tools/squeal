//! Isolated stores built from the same frozen SQL the TypeScript contracts check.
use std::{fs, path::Path, process::Command};
use tempfile::{TempDir, tempdir};

fn run(root: &Path, args: &[&str], code: i32) -> String {
    run_in(None, root, args, code)
}
fn run_in(session: Option<&str>, root: &Path, args: &[&str], code: i32) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_squeal"))
        .current_dir(root)
        .env_clear()
        .env("HOME", root)
        .env("SQUEAL_TEST_NOW_MS", "5000")
        .envs(session.map(|id| ("CLAUDE_CODE_SESSION_ID", id)))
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
    with_history(false)
}
fn with_history(history: bool) -> TempDir {
    let root = tempdir().unwrap();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let result = Command::new("python3")
        .arg("-I")
        .arg(dir.join("tests/store_commands/fixture.py"))
        .arg(dir.join("../../../test/contracts/store/schema.sql"))
        .arg(if history { "history" } else { "basic" })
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
    assert_eq!(
        json(root, &["code", "src", "--changed"], 0)["changedSince"]["scope"],
        "oldest"
    );
    assert!(
        json(root, &["code", "src", "--told"], 0)["functions"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(run(root, &["code", "src", "--changed", "--told"], 2).contains("do not combine"));
    fs::write(root.join("src/a.ts"), "edit").unwrap();
    let report = json(root, &["code", "src/a.ts"], 0);
    assert!(report["functions"].as_array().unwrap().is_empty());
    assert_eq!(report["files"][0]["reason"], "pending");
    assert_eq!(report["files"][0]["revision"], 2);
    assert_eq!(report["files"][0]["size"], 4);
    assert!(run(root, &["code", "src"], 0).contains("pending: changed since revision 2"));
    assert!(run(root, &["code", ".."], 1).contains("outside the worktree"));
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
#[test]
fn failures_filters_count_before_limit_and_include_other_worktrees() {
    let dir = fixture();
    let root = dir.path();
    let result = json(
        root,
        &[
            "failures",
            "test",
            "--check=no",
            "--check",
            "suite",
            "--error",
            "Bad",
            "--per-check",
            "--limit=1",
        ],
        0,
    );
    assert_eq!(result["total"], 2);
    assert_eq!(result["failures"].as_array().unwrap().len(), 1);
    assert_eq!(result["failures"][0]["recordedAt"], 4400);
    let result = json(
        root,
        &[
            "failures",
            "--since",
            "1s",
            "--all-worktrees",
            "--limit",
            "all",
        ],
        0,
    );
    assert_eq!(result["limit"], 3);
    assert_eq!(result["failures"][0]["worktreeId"], "other");
    assert!(run(root, &["failures", "--limit", "0"], 2).contains("positive whole number"));
    assert!(run(root, &["failures", "--since=30"], 2).contains("duration"));
    assert!(run(root, &["failures", ".."], 2).contains("outside"));
    assert!(run(root, &["failures", "--error", "unmatched"], 0).contains("No stored failures"));
}
#[test]
fn why_selects_the_producer_and_its_console_only() {
    let dir = fixture();
    let root = dir.path();
    let report = json(root, &["why", "adds", "--include-logs"], 0);
    assert_eq!(report["results"].as_array().unwrap().len(), 2);
    assert_eq!(report["history"][0]["kind"], "first-seen-fail");
    assert_eq!(report["runLog"]["console"]["total"], 1);
    let text = run(
        root,
        &["why", "test/a.ts > suite > adds", "--include-logs"],
        0,
    );
    assert!(text.contains("[stderr] test/a.ts: hello"));
    assert!(!text.contains("unrelated"));
    assert_eq!(
        json(root, &["why", "suite"], 1)["candidates"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert!(run(root, &["why", "none"], 1).contains("No check matches"));
    assert!(run(root, &["why"], 2).contains("expected one check name"));
}

#[test]
fn why_separates_replaced_results_from_the_original_log_and_keeps_old_failures() {
    let dir = with_history(true);
    let root = dir.path();
    let d = json(root, &["why", "adds", "--include-logs"], 0);
    assert_eq!(d["runLog"]["runId"], "run");
    assert_eq!(d["runLog"]["fromProducer"].as_bool(), Some(true));
    assert_eq!(d["runLog"]["console"]["total"], 1);
    assert_eq!(d["replacedAtKey"]["worktreeId"], "other");
    assert_eq!(d["results"].as_array().unwrap().len(), 20);
    assert_eq!(d["olderFailures"][0]["result"]["key"], "key");
    assert_eq!(d["olderFailures"][1]["result"]["key"], "old");
    assert_eq!(d["durations"]["results"], 22);
    assert_eq!(d["changedSince"]["paths"][0]["path"], "src/a.ts");
    assert_eq!(
        d["replacedFailures"][0]["failure"]["summary"],
        "Old failure"
    );
    assert!(run(root, &["why", "missing"], 1).contains("1 test file is queued"));
    let d = json(root, &["why", "subtracts"], 0);
    assert!(d["runLog"].is_null());
    assert_eq!(d["unknownRun"]["log"]["runId"], "run");
    let d = json(root, &["failures", "--per-check", "--limit=1"], 0);
    assert_eq!(d["total"], 2);
    assert_eq!(d["replaced"], 1);
    assert_eq!(d["failures"][0]["replacedBy"]["runId"], "pass");
}

/// All worktrees share one row for each list: another worktree's list says nothing of the imports here.
#[test]
fn why_names_changed_imports_only_from_a_list_that_holds_here() {
    let dir = fixture();
    let root = dir.path();
    let db = rusqlite::Connection::open(root.join(".git/squeal/store.sqlite")).unwrap();
    db.execute_batch(
        r#"UPDATE revisions SET changes='[{"path":"src/a.ts"}]';
        INSERT INTO test_files SELECT '','test/a.ts','["src/a.ts"]',1,'graph',1,id FROM worktrees;"#,
    )
    .unwrap();
    let said = || {
        let text = run_in(Some("demo"), root, &["why", "adds", "--json"], 0);
        squeal_json::parse(&text).unwrap()["changesInClosure"].clone()
    };
    assert_eq!(said()[0], "src/a.ts");
    db.execute_batch(
        "UPDATE test_files SET updated_by='other';
        INSERT INTO main.test_file_keys VALUES('other','','test/a.ts','key',1,NULL);",
    )
    .unwrap();
    assert_eq!(said()[0], "src/a.ts", "a list of the same key holds");
    for (here, there) in [
        ("'key'", "'elsewhere'"),
        ("'key'", "NULL"),
        ("NULL", "NULL"),
    ] {
        db.execute_batch(&format!(
            "UPDATE main.test_file_keys SET key=CASE worktree_id WHEN 'other' THEN {there} ELSE {here} END"
        ))
        .unwrap();
        assert!(said().is_null(), "{here} here, {there} in the other");
    }
}

#[test]
fn node_test_logs_use_file_index_and_cap_only_the_displayed_lines() {
    let dir = fixture();
    let root = dir.path();
    let node = root.join(".git/squeal/runs/run/node-test");
    fs::create_dir(&node).unwrap();
    fs::write(
        node.join("run.json"),
        r#"{"files":[{"testFile":"test/b.ts"},{"testFile":"test/a.ts"}]}"#,
    )
    .unwrap();
    fs::write(node.join("stdout-0.log"), "unrelated").unwrap();
    fs::write(node.join("stdout-1.log"), "hello\n").unwrap();
    fs::write(node.join("stderr-1.log"), "line\n".repeat(201)).unwrap();
    let result = json(root, &["why", "adds", "--include-logs"], 0);
    let log = &result["runLog"];
    assert_eq!(log["state"], "node-test");
    assert_eq!(log["console"]["total"], 202);
    assert_eq!(log["console"]["lines"].as_array().unwrap().len(), 200);
    assert_eq!(log["console"]["lines"][0], "[stdout] test/a.ts: hello");
    assert_eq!(log["console"]["lines"][1], "[stderr] test/a.ts: line");
    assert!(json(root, &["why", "adds"], 0)["runLog"]["console"].is_null());
}

#[test]
fn missing_and_unreadable_stores_never_create_or_replace_a_store() {
    let dir = fixture();
    let root = dir.path();
    let db = root.join(".git/squeal/lint.sqlite");
    fs::rename(&db, db.with_extension("bak")).unwrap();
    assert_eq!(json(root, &["lint", "src"], 0)["waiting"][0], "src");
    assert!(!db.exists());
    let damaged = "damaged ".repeat(60);
    fs::write(&db, &damaged).unwrap();
    assert!(run(root, &["lint"], 0).contains("damaged"));
    assert_eq!(fs::read_to_string(&db).unwrap(), damaged);
    let main = root.join(".git/squeal/store.sqlite");
    fs::rename(&main, main.with_extension("bak")).unwrap();
    for args in [
        &["why", "adds"][..],
        &["failures"],
        &["lint"],
        &["code", "src"],
    ] {
        assert_eq!(json(root, args, 1)["available"].as_bool(), Some(false));
    }
    assert!(!main.exists());
}
