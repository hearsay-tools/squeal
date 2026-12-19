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
struct Cap(Repo);
impl Cap {
    fn full() -> Self {
        let r = Repo::pair(PASS, FAIL);
        r.put("squeal.config.json",r#"{"daemon":{"maxCommitDaemons":1},"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false}}"#);
        r.put("a.test.mjs", PASS);
        r.git(&["commit", "-qam", "limit"]);
        let cap = Self(r);
        at(&cap.0, &["a.test.mjs", "--run"], 0);
        cap
    }
}
impl Drop for Cap {
    fn drop(&mut self) {
        self.0.cli(false, &["stop", "--at", "HEAD~2"]);
        drop(Cleanup(&self.0, false));
    }
}
#[test]
fn cap_timeout_no_second_tree() {
    let cap = Cap::full();
    let r = &cap.0;
    let before = r.git(&["worktree", "list", "--porcelain"]);
    let v = r.json(
        false,
        &["status", "--at=HEAD~2", "--run", "--wait=500", "a.test.mjs"],
        3,
    );
    assert_eq!(v["run"]["commit"]["late"].as_bool(), Some(true), "{v:?}");
    assert!(
        v["run"]["commit"]["problem"]
            .as_str()
            .unwrap()
            .contains("1 of 1")
    );
    assert_eq!(before, r.git(&["worktree", "list", "--porcelain"]));
}
#[test]
fn cap_wait_releases_lock() {
    let cap = Cap::full();
    let r = &cap.0;
    let mut child = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args([
            "status",
            "--at=HEAD~2",
            "--run",
            "--wait=12000",
            "a.test.mjs",
        ])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    thread::sleep(Duration::from_millis(750));
    let trees = r.git(&["worktree", "list", "--porcelain"]);
    r.output(false, &["stop", "--at", "HEAD~1"], 0);
    assert!(child.wait().unwrap().success());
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
#[test]
fn simultaneous_zero_wait_runs_serialize_admission() {
    let r = Repo::pair(PASS, FAIL);
    let _stop = Cleanup(&r, false);
    r.put("b.test.mjs", FAIL);
    r.output(false, &["start"], 0);
    let gate = std::sync::Barrier::new(2);
    thread::scope(|s| {
        let ask = |path| {
            gate.wait();
            at(&r, &[path, "--run", "--wait=0"], 3)
        };
        let a = s.spawn(move || ask("a.test.mjs"));
        let b = ask("b.test.mjs");
        let a = a.join().unwrap();
        for v in [&a, &b] {
            assert!(v["run"]["commit"]["problem"].is_null(), "{v:?}");
        }
        assert_eq!(tree(&a), tree(&b));
    });
    let v = at(&r, &["--wait=12000"], 0);
    assert_eq!(v["counts"]["pass -> fail"], 2);
}
