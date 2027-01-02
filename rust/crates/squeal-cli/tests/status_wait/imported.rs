//! 032-719: results of another clone, by `squeal import` or fetched from CI by
//! a stable daemon, count without a run. Real daemons, exports and stores.
use super::pruned::crates;
use super::*;
use std::path::Path;

mod observations;
mod python;
mod shared;

/// Two names come from outside the repository, as does the failure.
const TEST: &str = "import {test} from 'node:test'; import fs from 'node:fs';
const at=process.env.HOME+'/red'; const red=fs.existsSync(at);
test('one',()=>{}); if(!red)test('two',()=>{});
test(red?'red':'green',()=>{if(red)throw Error('red')});";

impl Repo {
    fn stable(&self, args: &[&str]) {
        let cli = crates().join("plugins/claude-code/dist/cli/squeal.mjs");
        let out = self.cmd("node").arg(cli).args(args).output().unwrap();
        assert!(out.status.success(), "{args:?} {out:?}");
    }
    fn state(&self) -> (String, String) {
        let s = self.status(&["--wait", "20000", "x.test.mjs"], 0);
        assert_eq!(s["wait"]["outcome"], "settled", "{s:?}");
        let file = &s["selection"]["testFiles"][0]["state"];
        let from = "SELECT coalesce(max(origin_worktree),'') FROM known_states";
        let from = self.store().query_row(from, [], |r| r.get(0)).unwrap();
        (file.as_str().unwrap().into(), from)
    }
    /// Listed, looked up and without a result. A wait would ask for a run.
    fn has_none(&self, case: &str) {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let mut cmd = self.cmd(env!("CARGO_BIN_EXE_squeal"));
            let out = cmd.args(["status", "--json"]).output().unwrap();
            // Without a store yet it says so.
            let s = parse(std::str::from_utf8(&out.stdout).unwrap()).unwrap();
            let n = |k: &str| s["testFileCounts"][k].as_i64().unwrap_or(0);
            assert_eq!(n("current"), 0, "{case} {s:?}");
            if n("unknown") + n("stale") == 1 && s["refinedRevision"] == s["revision"] {
                break;
            }
            assert!(Instant::now() < end, "{case} {s:?}");
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(self.count(RUNS), 0, "{case}");
    }
    /// 032-1427: nobody waits, edits or sends a hook, and no clock brings it in time.
    fn shown(&self) {
        let end = Instant::now() + Duration::from_secs(8);
        while self.status(&[], 0)["testFileCounts"]["current"] != 1 {
            assert!(Instant::now() < end, "{:?}", self.status(&[], 0));
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(self.count(RUNS), 0);
    }
}

/// A repository where nothing runs at a start, and an export of its results.
fn donor(shared: &str) -> (Repo, PathBuf) {
    donor_of("node:test", "lookup-only", shared)
}

fn donor_of(runner: &str, on_start: &str, shared: &str) -> (Repo, PathBuf) {
    let r = Repo::new();
    let app = match runner {
        "vitest" => "",
        _ => r#""nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"#,
    };
    let start = format!(r#""coverage":{{"enabled":false}},"baseline":{{"onStart":"{on_start}"}}"#);
    let config = format!("{{{app}{start}{shared}}}");
    fs::write(r.root.join("squeal.config.json"), config).unwrap();
    fs::write(r.root.join("x.test.mjs"), TEST.replace("node:test", runner)).unwrap();
    if runner == "vitest" {
        let config = "export default {test:{include:['*.test.mjs']}};";
        fs::write(r.root.join("vitest.config.mjs"), config).unwrap();
        r.git(&["add", "vitest.config.mjs"]);
        r.modules();
    }
    r.git(&["commit", "-qam", "tests"]);
    let mut child = r.start();
    r.run(&["run", "--all", "--wait"], 0);
    r.stop();
    assert!(child.wait().unwrap().success());
    let file = r.home.join("results.json.gz");
    r.run(&["export", "--out", file.to_str().unwrap()], 0);
    (r, file)
}

/// Another clone, without any result.
fn clone(of: &Path) -> Repo {
    let r = Repo::new();
    fs::remove_dir_all(&r.root).unwrap();
    let out = Command::new("git")
        .args(["clone", "-q"])
        .args([of, &r.root])
        .status();
    assert!(out.unwrap().success());
    fs::create_dir(r.root.join("node_modules")).unwrap();
    r
}

const RUNS: &str = "SELECT count(*) FROM runs";

/// Before the start, or beside a daemon that already looked.
fn counts(runner: &str, on_start: &str, beside: bool) {
    let (from, file) = donor_of(runner, on_start, "");
    let r = clone(&from.root);
    if runner == "vitest" {
        r.modules();
    }
    let test = r.root.join("x.test.mjs");
    let text = fs::read_to_string(&test).unwrap();
    let import = || r.run(&["import", file.to_str().unwrap()], 0);
    if !beside {
        import();
    }
    let mut child = r.start();
    if beside {
        r.has_none("before the import");
        import();
        r.shown();
    }
    let (state, origin) = r.state();
    assert_eq!(state, "current");
    assert!(origin.starts_with("import:"), "{origin}");
    assert_eq!(r.count(RUNS), 0);
    // It is there again after another state, and after a restart.
    fs::write(&test, format!("{text}// 2")).unwrap();
    assert_eq!(r.state(), ("current".into(), String::new()));
    assert_eq!(r.count(RUNS), 1);
    fs::write(&test, text).unwrap();
    assert_eq!(r.state().1, origin);
    r.stop();
    assert!(child.wait().unwrap().success());
    let mut child = r.start();
    assert_eq!(r.state(), ("current".into(), origin));
    assert_eq!(r.count(RUNS), 1);
    r.stop();
    assert!(child.wait().unwrap().success());
}

#[test]
fn an_import_before_a_start_counts_without_a_run() {
    counts("node:test", "lookup-only", false);
}

#[test]
fn an_import_beside_a_daemon_counts_without_a_run() {
    counts("node:test", "lookup-only", true);
}

#[test]
fn an_import_counts_where_a_start_runs_what_is_missing() {
    counts("node:test", "lookup-then-run-missing", false);
}

#[test]
#[ignore = "requires pnpm install"]
fn an_import_of_vitest_before_a_start_counts_without_a_run() {
    counts("vitest", "lookup-only", false);
}

#[test]
#[ignore = "requires pnpm install"]
fn an_import_of_vitest_beside_a_daemon_counts_without_a_run() {
    counts("vitest", "lookup-only", true);
}

/// The export of a CI run, as a stable daemon takes it from the remote.
#[test]
fn a_fetched_result_counts_without_a_run() {
    let (_from, remote) = shared::publish();
    stable_fetch(&remote);
}
fn stable_fetch(remote: &Path) {
    let r = clone(remote);
    r.stable(&["start"]);
    let end = Instant::now() + Duration::from_secs(30);
    let ended = "SELECT count(*) FROM sqlite_schema WHERE name='imports'";
    while r.count(ended) == 0 || r.count("SELECT count(*) FROM imports") == 0 {
        assert!(Instant::now() < end, "stable fetched nothing");
        std::thread::sleep(Duration::from_millis(50));
    }
    r.stable(&["stop"]);
    // What stable made of it is not what is asked here.
    let clear = "DELETE FROM main.known_states";
    r.store().execute_batch(clear).unwrap();
    let mut child = r.start();
    let (state, origin) = r.state();
    assert_eq!(state, "current");
    assert!(origin.starts_with("import:"), "{origin}");
    assert_eq!(r.count(RUNS), 0);
    r.stop();
    assert!(child.wait().unwrap().success());
}

/// Each of these leaves rows that say pass. None of them is the set that the
/// import gave.
#[test]
fn a_set_that_an_import_did_not_give_so_is_no_result() {
    let (from, file) = donor("");
    for change in [
        "DELETE FROM imports",
        "UPDATE imports SET header=replace(header,'\"keyFormat\":21','\"keyFormat\":20')",
        "DELETE FROM import_files",
        "UPDATE import_files SET key='other'",
        "UPDATE results SET outcome='fail' WHERE check_id=(SELECT id FROM checks WHERE full_name='one')",
        "UPDATE results SET recorded_at=recorded_at+1 WHERE check_id=(SELECT id FROM checks WHERE full_name='one')",
        "UPDATE results SET run_id='run' WHERE check_id=(SELECT id FROM checks WHERE full_name='one')",
        "DELETE FROM results WHERE check_id IN (SELECT id FROM checks WHERE kind='file')",
        "DELETE FROM results WHERE check_id IN (SELECT id FROM checks WHERE kind='test')",
    ] {
        let r = clone(&from.root);
        r.run(&["import", file.to_str().unwrap()], 0);
        assert!(r.store().execute(change, []).unwrap() > 0, "{change}");
        let mut child = r.start();
        r.has_none(change);
        r.run(&["run", "--all", "--wait"], 0);
        assert_eq!(r.state(), ("current".into(), String::new()), "{change}");
        r.stop();
        assert!(child.wait().unwrap().success());
    }
}

/// A run of a stable daemon at the import's key fails. It replaces the rows of
/// each check it knows, the file's own always, and leaves that of a test it
/// did not see. Its own rows go then, by the clean-up or one by one.
#[test]
fn what_a_failed_run_left_of_an_import_is_no_result() {
    let (from, file) = donor("");
    let run_rows = "SELECT count(*) FROM results WHERE run_id NOT GLOB 'import:*'";
    for case in ["clean-up", "file", "one", "red", "all"] {
        let r = clone(&from.root);
        r.run(&["import", file.to_str().unwrap()], 0);
        fs::write(r.home.join("red"), "").unwrap();
        r.stable(&["start"]);
        let cli = crates().join("plugins/claude-code/dist/cli/squeal.mjs");
        let run = ["run", "--all", "--force", "--wait"];
        let out = r.cmd("node").arg(cli).args(run).output().unwrap();
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        assert_eq!(r.count(run_rows), 3, "{case}");
        let left = "SELECT count(*) FROM results WHERE run_id GLOB 'import:*'";
        assert_eq!(r.count(left), 2, "{case}");
        if case == "clean-up" {
            r.stable(&["stop"]);
            // Newer results elsewhere: no rule keeps those of the old state.
            let test = r.root.join("x.test.mjs");
            fs::write(&test, "import test from 'node:test';test('one',()=>{});").unwrap();
            r.stable(&["start"]);
            r.stable(&["run", "--all", "--force", "--wait"]);
            r.stable(&["stop"]);
            let prune =
                crates().join("rust/crates/squeal-daemon/tests/registration/crossings/prune.mjs");
            let store = r.root.join(".git/squeal/store.sqlite");
            let out = r
                .cmd("node")
                .arg(prune)
                .arg(store)
                .arg("8")
                .output()
                .unwrap();
            assert!(out.status.success(), "{out:?}");
            fs::write(&test, TEST).unwrap();
        } else {
            r.stable(&["stop"]);
            let of = match case {
                "file" => "kind='file'",
                "all" => "1",
                name => &format!("full_name='{name}'"),
            };
            let sql = format!(
                "DELETE FROM results WHERE run_id NOT GLOB 'import:*'
                 AND check_id IN (SELECT id FROM checks WHERE {of})"
            );
            assert!(r.store().execute(&sql, []).unwrap() > 0, "{case}");
            r.store()
                .execute_batch("DELETE FROM main.known_states")
                .unwrap();
        }
        let mut child = r.start();
        r.run(&["run", "--all", "--wait"], 1);
        let s = r.status(&["--wait", "20000", "x.test.mjs"], 1);
        assert_eq!(s["selection"]["result"], "fail", "{case} {s:?}");
        r.stop();
        assert!(child.wait().unwrap().success());
    }
}

const CUT: &str =
    "DELETE FROM results WHERE check_id=(SELECT id FROM checks WHERE full_name='green')";

/// The clean-up can take only the failure of a set. The rest reads as a pass.
/// Of a set without a record, such as stable's, no one can tell.
#[test]
fn a_set_that_is_not_known_to_be_whole_is_not_exported() {
    let no_record = r#"UPDATE runs SET test_files=replace(test_files,'"sets"','"x"')"#;
    for change in [CUT, no_record] {
        let (r, file) = donor("");
        fs::remove_file(&file).unwrap();
        assert_eq!(r.store().execute(change, []).unwrap(), 1);
        r.run(&["export", "--out", file.to_str().unwrap()], 1);
        assert!(!file.exists(), "{change}");
    }
}

/// The TypeScript export looks at no record, so the cut set reads as a pass.
#[test]
fn an_export_that_did_not_check_its_sets_gives_no_result() {
    let (from, file) = donor("");
    assert_eq!(from.store().execute(CUT, []).unwrap(), 1);
    from.stable(&["export", "--out", file.to_str().unwrap()]);
    let r = clone(&from.root);
    r.run(&["import", file.to_str().unwrap()], 0);
    let mut child = r.start();
    r.has_none("a cut set");
    r.run(&["run", "--all", "--wait"], 0);
    assert_eq!(r.state(), ("current".into(), String::new()));
    r.stop();
    assert!(child.wait().unwrap().success());
}

/// A clone passes on what it was given, but not what is left of it.
#[test]
fn an_import_is_exported_again_while_it_is_whole() {
    let (from, file) = donor("");
    let second = clone(&from.root);
    second.run(&["import", file.to_str().unwrap()], 0);
    let mut child = second.start();
    assert_eq!(second.state().0, "current");
    second.stop();
    assert!(child.wait().unwrap().success());
    fs::remove_file(&file).unwrap();
    second.run(&["export", "--out", file.to_str().unwrap()], 0);

    let r = clone(&from.root);
    r.run(&["import", file.to_str().unwrap()], 0);
    let mut child = r.start();
    let (state, origin) = r.state();
    assert_eq!(state, "current");
    assert!(origin.starts_with("import:"), "{origin}");
    assert_eq!(r.count(RUNS), 0);
    r.stop();
    assert!(child.wait().unwrap().success());

    fs::remove_file(&file).unwrap();
    let gone = "DELETE FROM results WHERE check_id IN (SELECT id FROM checks WHERE kind='file')";
    assert_eq!(second.store().execute(gone, []).unwrap(), 1);
    second.run(&["export", "--out", file.to_str().unwrap()], 1);
    assert!(!file.exists());
}

/// 032-1054: the newest import costs a second on a large store. `start` does
/// not name it, as in the stable release.
#[test]
fn a_start_tells_nothing_of_an_import_that_status_names() {
    let (from, file) = donor("");
    let r = clone(&from.root);
    r.run(&["import", file.to_str().unwrap()], 0);
    let mut child = r.start();
    r.state();
    let other = "INSERT INTO environments
          SELECT 'there',replace(descriptor,'\"platform\":\"','\"platform\":\"not-'),1
          FROM environments WHERE hash=(SELECT max(environment) FROM import_files);
        UPDATE import_files SET key='other',environment='there';
        UPDATE import_exported_files SET key='other',environment='there';";
    r.store().execute_batch(other).unwrap();
    let named = |text: &str| text.contains("not-");
    let status = r.run(&["status"], 0);
    assert!(named(&status), "{status}");
    let start = r.run(&["start"], 0);
    assert!(start.contains("Known failures: 0"), "{start}");
    assert!(!named(&start), "{start}");
    r.stop();
    assert!(child.wait().unwrap().success());
}
