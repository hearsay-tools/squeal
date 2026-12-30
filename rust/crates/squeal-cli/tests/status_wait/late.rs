//! 032-1207, found in its review: what a wait may say when no look follows its
//! last pause. The new pacing leaves out a look that cannot finish. A verdict
//! that rests on such a look, and an edit that only it would see, are lost.
use super::{
    Repo,
    boundary::spawn_via,
    kept::{PASSED, RUNS, WAIT, ms, reader, state},
    pace::{blocked, finish, release, spawn},
    relay::{Relay, STATUS, Seen},
};
use std::{
    fs,
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
    thread::sleep,
};

fn signal(name: &str, pid: u32) {
    let pid = pid.to_string();
    let done = Command::new("kill").args([name, &pid]).status().unwrap();
    assert!(done.success());
}

// The wait has a pass and pauses for lint. It wakes late, with less time than
// its fastest look took, and another wait has proved a failure meanwhile.
#[test]
fn a_verdict_from_before_a_pause_for_lint_is_no_verdict_after_it() {
    let eslint =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/eslint");
    if !eslint.exists() {
        return;
    }
    let r = Repo::new();
    let put = |path: &str, text: &str| fs::write(r.root.join(path), text).unwrap();
    std::os::unix::fs::symlink(
        eslint.canonicalize().unwrap(),
        r.root.join("node_modules/eslint"),
    )
    .unwrap();
    put(".gitignore", "node_modules/\n");
    put("package.json", "{}");
    put(
        "eslint.config.mjs",
        "export default [{rules:{'no-debugger':'error'}}];",
    );
    put(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"lint":{"enabled":true,"tools":["eslint"],"include":["**/*.mjs"]},"coverage":{"enabled":false}}"#,
    );
    put(
        RUNS,
        "import test from 'node:test'; debugger; test('pass',()=>{});",
    );
    let mut daemon = r.start();
    r.run(&["run", "lint", "--wait", "20000"], 1);
    r.status(&[RUNS, "--wait=15000"], 0);
    // Lint lags behind, so the wait pauses for it.
    let db = rusqlite::Connection::open(r.root.join(".git/squeal/lint.sqlite")).unwrap();
    let lag =
        "UPDATE meta SET value=json_set(value, '$.revision', -1) WHERE key LIKE 'lint-cursor:%'";
    assert!(db.execute(lag, []).unwrap() > 0);
    let once = AtomicBool::new(false);
    let relay = Relay::new(&r, move |s: &Seen| {
        if s.tag == STATUS && !once.swap(true, Ordering::SeqCst) {
            sleep(ms(1100));
        }
        false
    });
    let (child, start) = spawn_via(&r, &relay, &["--wait=3700", RUNS]);
    sleep(ms(2320).saturating_sub(start.elapsed()));
    let calls = relay.calls();
    let proofs = calls.iter().filter(|c| c.checkpoint_proof() && c.success());
    let proofs = proofs.count();
    // Only this client sleeps through its planned wake, never the daemon.
    signal("-STOP", child.id());
    put(
        RUNS,
        "import test from 'node:test'; test('fail',()=>{throw Error('late edit')});",
    );
    let red = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args(["status", "--json", "--wait=700", RUNS])
        .output()
        .unwrap();
    let seen = start.elapsed();
    sleep(ms(3150).saturating_sub(start.elapsed()));
    signal("-CONT", child.id());
    let (code, v, text) = finish(child);
    relay.drain();
    r.stop();
    assert!(daemon.wait().unwrap().success());
    let why = format!("calls:{}\n{text}\n{v}", relay.timeline());
    assert!(proofs >= 2 && seen < ms(3150), "{proofs} {seen:?} {why}");
    assert_eq!(red.status.code(), Some(1), "{why}");
    let sel = &v["selection"];
    assert_eq!(code, Some(3), "{why}");
    assert_eq!(sel["result"], "none", "{why}");
    assert_eq!(sel["reason"], "unsynced", "{why}");
    assert_eq!(sel["verdict"]["revision"], 1, "{why}");
    assert_eq!(state(sel, RUNS)["verdict"], "fail", "{why}");
}

// The daemon is busy to the deadline. The client itself reads on disk that a
// named file changed after the proof.
#[test]
fn an_edit_that_only_the_disk_tells_is_not_hidden() {
    let r = Repo::new();
    let put = |path: &str, text: &str| fs::write(r.root.join(path), text).unwrap();
    put(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"inputs":{"*.test.mjs":["*.txt"]},"coverage":{"enabled":false}}"#,
    );
    put("data.txt", "one");
    put(PASSED, "import test from 'node:test';test('a',()=>{});");
    let mut daemon = r.start();
    r.status(&["--wait=10000", PASSED], 0);
    blocked(&r, RUNS, "");
    r.status(&["--wait=300", RUNS], 3);
    r.status(&["--wait=10000", PASSED], 0);
    let (child, start) = spawn(&r, &["--wait=3500", "data.txt"]);
    sleep(ms(1650).saturating_sub(start.elapsed()));
    signal("-STOP", daemon.id());
    put("data.txt", "edited on disk");
    let output = child.wait_with_output();
    signal("-CONT", daemon.id());
    release(&r);
    let out = output.unwrap();
    let v = squeal_json::parse(&String::from_utf8(out.stdout).unwrap()).unwrap();
    let text = String::from_utf8(out.stderr).unwrap();
    let why = format!("{text}\n{v}");
    r.stop();
    daemon.wait().unwrap();
    let sel = &v["selection"];
    assert_eq!(out.status.code(), Some(3), "{why}");
    assert_eq!(sel["reason"], "unsynced", "{why}");
    assert_eq!(sel["unseen"][0]["path"], "data.txt", "{why}");
    assert_eq!(state(sel, PASSED)["state"], "unseen-edit", "{why}");
}

// As `no_look_starts_with_less_time_than_the_fastest_one_took`: the last look
// ends some 200 ms before the deadline. No later look can see this edit.
#[test]
fn an_edit_after_the_last_look_is_not_hidden() {
    let r = reader("");
    let relay = Relay::new(&r, |s: &Seen| {
        if s.tag == STATUS {
            sleep(ms(if s.pass < ms(WAIT - 800) { 500 } else { 300 }));
        }
        false
    });
    let (child, start) = spawn_via(&r, &relay, &[&format!("--wait={WAIT}"), "data.txt"]);
    sleep(ms(WAIT - 120).saturating_sub(start.elapsed()));
    fs::write(r.root.join("data.txt"), "new").unwrap();
    let (code, v, text) = finish(child);
    release(&r);
    relay.drain();
    let why = format!("calls:{}\n{text}\n{v}", relay.timeline());
    assert_eq!(code, Some(3), "{why}");
    assert_eq!(v["selection"]["reason"], "unsynced", "{why}");
}
