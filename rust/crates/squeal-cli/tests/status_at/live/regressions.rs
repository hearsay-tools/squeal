use super::*;
use std::{
    thread,
    time::{Duration, Instant},
};

fn at(r: &Repo, extra: &[&str], code: i32) -> Value {
    let mut args = vec!["status", "--at=HEAD~1"];
    args.extend(extra);
    r.json(false, &args, code)
}
fn tree(v: &Value) -> &Path {
    Path::new(v["run"]["commit"]["tree"].as_str().unwrap())
}
fn until(mut ready: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !ready() {
        assert!(Instant::now() < end, "fixture never ready");
        thread::sleep(Duration::from_millis(40));
    }
}
#[test]
fn modified_after_completion_and_former() {
    let r = Repo::pair(PASS, FAIL);
    let _stop = Cleanup(&r, false);
    let v = at(&r, &["a.test.mjs", "--run"], 0);
    fs::write(tree(&v).join("a.test.mjs"), FAIL).unwrap();
    thread::sleep(Duration::from_secs(1));
    let check = || {
        let out = r.cli(
            false,
            &[
                "status",
                "--at=HEAD~1",
                "--wait=4000",
                "a.test.mjs",
                "--json",
            ],
        );
        let v = squeal_json::parse(&String::from_utf8(out.stdout).unwrap()).unwrap();
        assert!(
            v["counts"]["pass -> fail"] == 1 || v["files"][0]["at"]["state"] == "not comparable",
            "{v:?}"
        );
    };
    check();
    r.output(false, &["stop", "--at", "HEAD~1"], 0);
    check();
}
#[test]
fn mutation_in_flight_invalidates_refresh() {
    let r = Repo::pair(
        "import test from 'node:test';import {writeFileSync} from 'node:fs';test('works',async()=>{writeFileSync('a.test.mjs','throw Error()');await new Promise(r=>setTimeout(r,500))})",
        FAIL,
    );
    let _stop = Cleanup(&r, false);
    let v = at(&r, &["a.test.mjs", "--run", "--wait=8000"], 3);
    assert_eq!(v["files"][0]["at"]["state"], "not comparable", "{v:?}");
}
#[test]
fn accepts_both_zero_wait_asks_while_installing() {
    let r = Repo::pair(PASS, FAIL);
    r.put(
        "package.json",
        r#"{"scripts":{"preinstall":"node -e \"setTimeout(()=>{},2800)\""}}"#,
    );
    r.put("a.test.mjs", PASS);
    r.git(&["commit", "-qam", "installer"]);
    r.put("a.test.mjs", FAIL);
    r.git(&["commit", "-qam", "change"]);
    r.put("b.test.mjs", FAIL);
    let _stop = Cleanup(&r, false);
    for path in ["a.test.mjs", "b.test.mjs"] {
        let v = at(&r, &[path, "--run", "--wait=0"], 3);
        assert_eq!(v["run"]["commit"]["setup"], "install");
        assert_eq!(v["now"]["kind"], "daemon", "{v:?}");
        assert!(v["run"]["now"]["problem"].is_null(), "{v:?}");
        assert_eq!(v["run"]["now"]["files"], 1, "{v:?}");
        assert_eq!(v["run"]["now"]["reached"].as_bool(), Some(true), "{v:?}");
    }
    let v = at(&r, &["b.test.mjs", "--wait=12000"], 0);
    assert_eq!(v["run"]["commit"]["files"], 1);
    assert_eq!(v["counts"]["pass -> fail"], 1);
    at(&r, &["a.test.mjs", "--wait=8000"], 0);
}
fn assert_idle(r: &Repo) {
    let v = at(r, &["--wait=1000"], 3);
    assert_eq!(v["run"]["notSelected"], 0, "{v:?}");
    assert_eq!(v["run"]["idle"]["commit"], 1, "{v:?}");
    assert!(v["run"]["idle"]["queues"]["commit"].is_null());
    assert!(
        v["run"]["idle"]["command"]
            .as_str()
            .unwrap()
            .ends_with(" --run")
    );
}
#[test]
fn dirty_after_wide_is_idle() {
    let r = Repo::pair(PASS, FAIL);
    let _stop = Cleanup(&r, false);
    at(&r, &["--run"], 3);
    r.put("b.test.mjs", FAIL);
    until(|| at(&r, &["--wait=0"], 3)["files"][1]["now"]["state"] == "fail");
    assert_idle(&r);
    let v = at(&r, &["b.test.mjs", "--wait=0"], 3);
    assert!(v["scope"]["selects"].is_null(), "{v:?}");
}
#[test]
fn narrow_then_wide_join_is_idle() {
    let r = Repo::pair(PASS, FAIL);
    let _stop = Cleanup(&r, false);
    r.put("b.test.mjs", FAIL);
    at(&r, &["a.test.mjs", "--run"], 0);
    r.output(false, &["run", "--all", "--wait=8000"], 1);
    assert_idle(&r);
}
#[test]
fn reverted_on_disk_is_not_changed_since() {
    let r = Repo::pair(PASS, FAIL);
    let _stop = Cleanup(&r, false);
    r.put("a.test.mjs", PASS);
    for flag in ["--run", "--wait"] {
        let v = at(&r, &["a.test.mjs", flag], 0);
        assert!(v["files"][0]["at"]["changedSince"].is_null(), "{v:?}");
    }
}
#[test]
fn deleted_source_reads_both_stored_results() {
    let r = Repo::pair(PASS, FAIL);
    let _stop = Cleanup(&r, false);
    r.put("a.test.mjs", &format!("import './dep.mjs';{PASS}"));
    r.put("dep.mjs", "export default 1;");
    r.git(&["add", "."]);
    r.git(&["commit", "-qm", "reader"]);
    r.git(&["rm", "dep.mjs"]);
    r.put("a.test.mjs", FAIL);
    r.git(&["commit", "-qam", "removed"]);
    at(&r, &["a.test.mjs", "--run"], 0);
    r.output(false, &["stop", "--at", "HEAD~1"], 0);
    r.output(false, &["stop"], 0);
    assert_eq!(at(&r, &["dep.mjs"], 0)["counts"]["pass -> fail"], 1);
}
struct Cap(Repo, bool);
impl Cap {
    fn full(ts: bool) -> Self {
        let r = Repo::pair(PASS, FAIL);
        r.put("squeal.config.json",r#"{"daemon":{"maxCommitDaemons":1},"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false}}"#);
        r.put("a.test.mjs", PASS);
        r.git(&["commit", "-qam", "limit"]);
        let cap = Self(r, ts);
        cap.0.start(ts);
        cap.0
            .json(ts, &["status", "--at=HEAD~1", "a.test.mjs", "--run"], 0);
        cap
    }
}
impl Drop for Cap {
    fn drop(&mut self) {
        self.0.cli(self.1, &["stop", "--at", "HEAD~2"]);
        drop(Cleanup(&self.0, self.1));
    }
}
#[test]
fn cap_timeout_no_second_tree() {
    let timeout = |ts| {
        let cap = Cap::full(ts);
        let r = &cap.0;
        let before = r.git(&["worktree", "list", "--porcelain"]);
        let v = r.json(
            ts,
            &["status", "--at=HEAD~2", "--run", "--wait=650", "a.test.mjs"],
            3,
        );
        assert_eq!(v["run"]["commit"]["late"].as_bool(), Some(true), "{v:?}");
        assert_eq!(before, r.git(&["worktree", "list", "--porcelain"]));
        let commit = r.git(&["rev-parse", "HEAD~1"]);
        let reason = format!(
            "the call's wait ended before a commit worktree was free (waiting for a place: 1 of 1 commit worktrees live ({}))",
            &commit[..12]
        );
        let row = v["files"][0]["at"].clone();
        assert_eq!(
            row,
            squeal_json::object! {"state"=>"not determined", "reason"=>&reason},
            "ts={ts}, {v:?}"
        );
        assert_eq!(v["run"]["commit"]["problem"], reason.as_str());
        row
    };
    compare_live(timeout);
}
#[test]
fn cap_wait_releases_lock() {
    let cap = Cap::full(false);
    let r = &cap.0;
    let mut child = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args([
            "status",
            "--at=HEAD~2",
            "--run",
            "--wait=15000",
            "--json",
            "a.test.mjs",
        ])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    thread::sleep(Duration::from_millis(750));
    let waiting = child.try_wait().unwrap().is_none();
    let trees = r.git(&["worktree", "list", "--porcelain"]);
    r.output(false, &["stop", "--at", "HEAD~1"], 0);
    let output = child.wait_with_output().unwrap();
    assert!(
        waiting && output.status.success(),
        "waiting={waiting}: {output:?}"
    );
    let result = squeal_json::parse(std::str::from_utf8(&output.stdout).unwrap()).unwrap();
    assert_eq!(
        result["run"]["commit"]["reached"].as_bool(),
        Some(true),
        "{output:?}"
    );
    assert_eq!(trees.matches("worktree ").count(), 2, "{trees}");
}
#[test]
fn cap_wait_survives_concurrent_retirement_overlap() {
    let cap = Cap::full(false);
    let r = &cap.0;
    let mut child = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args([
            "status",
            "--at=HEAD~2",
            "--run",
            "--wait=15000",
            "--json",
            "a.test.mjs",
        ])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    thread::sleep(Duration::from_millis(750));
    let waiting = child.try_wait().unwrap().is_none();
    let db = rusqlite::Connection::open(r.0.path().join("repo/.git/squeal/store.sqlite")).unwrap();
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    let stop = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args(["stop", "--at", "HEAD~1"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    // Hold main-store write lock briefly across stop so HEAD~1's registration
    // stays in phase == "retiring" while the waiter sweeps under checkouts.lock.
    thread::sleep(Duration::from_millis(100));
    db.execute_batch("ROLLBACK").unwrap();
    let stop_out = stop.wait_with_output().unwrap();
    assert!(stop_out.status.success(), "{stop_out:?}");
    let output = child.wait_with_output().unwrap();
    assert!(
        waiting && output.status.success(),
        "waiting={waiting}: {output:?}"
    );
    let result = squeal_json::parse(std::str::from_utf8(&output.stdout).unwrap()).unwrap();
    assert_eq!(
        result["run"]["commit"]["reached"].as_bool(),
        Some(true),
        "{output:?}"
    );
    assert_eq!(result["files"][0]["change"], "unchanged", "{result:?}");
}
#[test]
fn cap_wait_times_out_cleanly_during_concurrent_retirement_overlap() {
    let cap = Cap::full(false);
    let r = &cap.0;
    let db = rusqlite::Connection::open(r.0.path().join("repo/.git/squeal/store.sqlite")).unwrap();
    let lock_path = r.0.path().join("repo/.git/squeal/checkouts.lock");
    let mut child = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args([
            "status",
            "--at=HEAD~2",
            "--run",
            "--wait=500",
            "--json",
            "a.test.mjs",
        ])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    thread::sleep(Duration::from_millis(370));
    let waiting = child.try_wait().unwrap().is_none();
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    let stop = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args(["stop", "--at", "HEAD~1"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    // Hold the main store's write lock across the waiter's 500 ms deadline.
    // The waiter may keep checkouts.lock until then, counted from its own
    // start, so a busy machine moves that moment. It must be free while the
    // store is still held.
    let mut lock_free = false;
    let held = std::time::Instant::now();
    while held.elapsed() < Duration::from_millis(180)
        || !lock_free && held.elapsed() < Duration::from_secs(3)
    {
        if let Ok(lock_db) = rusqlite::Connection::open(&lock_path)
            && lock_db.busy_timeout(Duration::ZERO).is_ok()
            && lock_db
                .execute_batch("PRAGMA locking_mode=EXCLUSIVE; BEGIN EXCLUSIVE")
                .is_ok()
        {
            let _ = lock_db.execute_batch("ROLLBACK");
            lock_free = true;
        }
        thread::sleep(Duration::from_millis(15));
    }
    db.execute_batch("ROLLBACK").unwrap();
    let stop_out = stop.wait_with_output().unwrap();
    assert!(stop_out.status.success(), "{stop_out:?}");
    let output = child.wait_with_output().unwrap();
    assert!(waiting, "waiter exited before overlap: {output:?}");
    assert!(lock_free, "checkouts.lock stayed held during retirement");
    let result = squeal_json::parse(std::str::from_utf8(&output.stdout).unwrap()).unwrap();
    let problem = result["run"]["commit"]["problem"].as_str().unwrap_or("");
    assert!(
        !problem.contains("still holds its lock")
            && !problem.contains("invalid data")
            && !problem.contains("unexpected end of file"),
        "unexpected non-timeout problem: {problem}"
    );
    match result["run"]["commit"]["reached"].as_bool() {
        Some(false) => {
            assert_eq!(output.status.code(), Some(3), "{output:?}");
            assert_eq!(
                result["run"]["commit"]["late"].as_bool(),
                Some(true),
                "{result:?}"
            );
            let trees = r.git(&["worktree", "list", "--porcelain"]);
            assert_eq!(trees.matches("worktree ").count(), 1, "{trees}");
        }
        Some(true) => {
            assert!(result["run"]["commit"]["problem"].is_null(), "{result:?}");
        }
        other => panic!("unexpected reached={other:?}: {result:?}"),
    }
}
#[test]
fn cap_wait_keeps_active_tree_when_socket_unreachable_and_lifetime_held() {
    let cap = Cap::full(false);
    let r = &cap.0;
    let checkouts = r.0.path().join("repo/.git/squeal/checkouts");
    let entry = fs::read_dir(&checkouts)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.is_dir())
        .expect("commit checkout");
    // Ask only the commit lease to exit while keeping the clone daemon alive
    // with HEAD~1 registered. Then run a waiter in a distinct empty runtime
    // dir so the socket is absent while daemon-lifetime.lock is still held.
    let marker: Value =
        squeal_json::parse(&fs::read_to_string(entry.join("marker.json")).unwrap()).unwrap();
    let pid = marker["daemon"]["pid"].as_i64().expect("lease pid");
    let stop_dir = entry.join(format!("run/native-{pid}/stop"));
    fs::create_dir_all(&stop_dir).unwrap();
    // No stop tells it that the registration has ended, so it waits 10 s.
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    while squeal_presence::host::pid_runs(pid) && std::time::Instant::now() < deadline {
        thread::sleep(Duration::from_millis(20));
    }
    assert!(!squeal_presence::host::pid_runs(pid), "lease still alive");

    let other_runtime = r.0.path().join("other-runtime");
    fs::create_dir(&other_runtime).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&other_runtime, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let lock_path = r.0.path().join("repo/.git/squeal/checkouts.lock");
    let mut child = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .env("XDG_RUNTIME_DIR", &other_runtime)
        .args([
            "status",
            "--at=HEAD~2",
            "--run",
            "--wait=500",
            "--json",
            "a.test.mjs",
        ])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    // Confirm checkouts.lock (SQLite EXCLUSIVE) is acquirable while the waiter
    // is actively yielding on the held lifetime lock before its deadline ends.
    let mut lock_free = false;
    let probe_end = std::time::Instant::now() + Duration::from_millis(400);
    while std::time::Instant::now() < probe_end {
        if child.try_wait().unwrap().is_some() {
            break;
        }
        if let Ok(lock_db) = rusqlite::Connection::open(&lock_path)
            && lock_db.busy_timeout(Duration::ZERO).is_ok()
            && lock_db
                .execute_batch("PRAGMA locking_mode=EXCLUSIVE; BEGIN EXCLUSIVE")
                .is_ok()
        {
            let _ = lock_db.execute_batch("ROLLBACK");
            lock_free = true;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let output = child.wait_with_output().unwrap();
    assert!(lock_free, "checkouts.lock stayed held during yielded wait");
    assert_eq!(output.status.code(), Some(3), "{output:?}");
    let result = squeal_json::parse(std::str::from_utf8(&output.stdout).unwrap()).unwrap();
    assert_eq!(
        result["run"]["commit"]["reached"].as_bool(),
        Some(false),
        "{result:?}"
    );
    assert_eq!(
        result["run"]["commit"]["late"].as_bool(),
        Some(true),
        "{result:?}"
    );
    let problem = result["run"]["commit"]["problem"].as_str().unwrap_or("");
    assert!(
        !problem.contains("still holds its lock")
            && !problem.contains("invalid data")
            && !problem.contains("unexpected end of file"),
        "unexpected problem: {problem}"
    );
    // Original HEAD~1 tree must NOT have been deleted while the daemon held its lock.
    assert!(entry.join("tree").is_dir(), "active tree was deleted");
    let trees = r.git(&["worktree", "list", "--porcelain"]);
    assert_eq!(trees.matches("worktree ").count(), 2, "{trees}");
}
#[test]
fn dead_lease_is_reacquired() {
    let r = Repo::pair(PASS, FAIL);
    let _stop = Cleanup(&r, false);
    let v = at(&r, &["a.test.mjs", "--run"], 0);
    let marker = tree(&v).parent().unwrap().join("marker.json");
    let pid = || {
        squeal_json::parse(&fs::read_to_string(&marker).unwrap()).unwrap()["daemon"]["pid"]
            .as_i64()
            .unwrap()
            .to_string()
    };
    let old = pid();
    let ps = r
        .cmd("ps")
        .args(["-ww", "-p", &old, "-o", "command="])
        .output()
        .unwrap();
    let argv = String::from_utf8(ps.stdout).unwrap();
    assert!(argv.contains("--commit-lease") && argv.contains(v["commit"].as_str().unwrap()));
    assert!(
        r.cmd("kill")
            .args(["-KILL", &old])
            .status()
            .unwrap()
            .success()
    );
    until(|| {
        !r.cmd("kill")
            .args(["-0", &old])
            .output()
            .unwrap()
            .status
            .success()
    });
    at(&r, &["a.test.mjs", "--run"], 0);
    assert_ne!(old, pid());
}
#[test]
fn restored_checkout_does_not_hide_an_in_flight_write() {
    let r = Repo::pair(
        "import test from 'node:test';import {readFileSync,writeFileSync} from 'node:fs';test('works',async()=>{const p='unused.txt';const old=readFileSync(p);await new Promise(r=>setTimeout(r,150));writeFileSync(p,'different');const value=readFileSync(p,'utf8');writeFileSync(p,old);if(value==='different')throw Error('wrong bytes')})",
        FAIL,
    );
    let _stop = Cleanup(&r, false);
    let v = at(&r, &["a.test.mjs", "--run", "--wait=8000"], 3);
    assert_eq!(v["files"][0]["at"]["state"], "not comparable", "{v:?}");
    let v = at(&r, &["a.test.mjs", "--wait=0"], 3);
    assert_eq!(v["files"][0]["at"]["state"], "not comparable", "{v:?}");
    r.output(false, &["stop", "--at", "HEAD~1"], 0);
    for flag in ["--wait", "--run"] {
        let v = at(&r, &["a.test.mjs", flag], 3);
        assert_eq!(v["files"][0]["at"]["state"], "not comparable", "{v:?}");
    }
}
// 032-350: two zero-wait asks admit both sides, then a join sees both
// results. A worktree daemon publishing the other file's result must not
// refuse a current-side request (CI 50722575118, 50563879643).
// `cold`: neither side has a result yet, so each ask exits 3.
fn ask_both(r: &Repo, first: &str, second: &str, cold: bool) -> std::path::PathBuf {
    let gate = std::sync::Barrier::new(2);
    thread::scope(|s| {
        let ask = |path| {
            gate.wait();
            let out = r.cli(
                false,
                &["status", "--at=HEAD~1", path, "--run", "--wait=0", "--json"],
            );
            let v = squeal_json::parse(&String::from_utf8_lossy(&out.stdout)).unwrap();
            // Exit 0 only for a complete comparison of known states.
            let state =
                |f: &Value, side: &str| matches!(f[side]["state"].as_str(), Some("pass" | "fail"));
            let files = v["files"].as_array().unwrap();
            let complete =
                !files.is_empty() && files.iter().all(|f| state(f, "at") && state(f, "now"));
            assert!(!(cold && complete), "{v:?}");
            assert_eq!(
                out.status.code(),
                Some(if complete { 0 } else { 3 }),
                "{out:?}"
            );
            assert!(v["run"]["commit"]["problem"].is_null(), "{v:?}");
            assert!(v["run"]["now"]["problem"].is_null(), "{v:?}");
            v
        };
        let spawned = s.spawn(move || ask(first));
        let asked = ask(second);
        let spawned = spawned.join().unwrap();
        assert_eq!(tree(&spawned), tree(&asked));
        tree(&asked).to_path_buf()
    })
}
#[test]
fn simultaneous_zero_wait_runs_serialize_admission() {
    let r = Repo::pair(PASS, FAIL);
    let _stop = Cleanup(&r, false);
    r.put("b.test.mjs", FAIL);
    r.output(false, &["start"], 0);
    let tree = ask_both(&r, "a.test.mjs", "b.test.mjs", true);
    let v = at(&r, &["--wait=12000"], 0);
    assert_eq!(v["counts"]["pass -> fail"], 2, "{v:?}");
    // Reversed, on the reused checkout and daemons, with new current keys.
    // The worktree daemon may run an edited file before the ask.
    let again = "import test from 'node:test';test('again',()=>{throw Error('ouch')})";
    r.put("a.test.mjs", again);
    r.put("b.test.mjs", again);
    assert_eq!(ask_both(&r, "b.test.mjs", "a.test.mjs", false), tree);
    let v = at(&r, &["--wait=12000"], 0);
    assert_eq!(v["counts"]["pass -> fail"], 2, "{v:?}");
}
// b keeps its commit bytes, so both sides read it at one key.
#[test]
fn simultaneous_zero_wait_runs_join_a_shared_key() {
    let r = Repo::pair(PASS, FAIL);
    let _stop = Cleanup(&r, false);
    r.output(false, &["start"], 0);
    ask_both(&r, "b.test.mjs", "a.test.mjs", false);
    let v = at(&r, &["--wait=12000"], 0);
    assert_eq!(v["counts"]["pass -> fail"], 1, "{v:?}");
    assert_eq!(v["counts"]["unchanged"], 1, "{v:?}");
    let b = &v["files"][1];
    assert_eq!(b["path"], "b.test.mjs", "{v:?}");
    let key = b["at"]["key"].as_str().filter(|k| !k.is_empty());
    assert!(key.is_some(), "{v:?}");
    assert_eq!(key, b["now"]["key"].as_str(), "{v:?}");
}
