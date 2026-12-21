//! A wait the agent asked for polls once a second (011 C6, row 011-42),
//! and still looks once more just before its deadline (beta.5 R5 W1, W2).
use super::Repo;
use squeal_json::{Value, parse};
use std::{
    fs,
    process::{Child, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};

/// Each test file runs until `../release` exists, then `verdict`. A new
/// nonce each time: identical content would keep the earlier key's result.
pub(super) fn blocked(r: &Repo, name: &str, verdict: &str) {
    blocked_on(r, name, verdict, "release");
}

/// As [`blocked`], released by its own `../<gate>` file.
pub(super) fn blocked_on(r: &Repo, name: &str, verdict: &str, gate: &str) {
    let _ = fs::remove_file(r.home.join(gate));
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    fs::write(
        r.root.join(name),
        format!(
            "import test from 'node:test';import {{existsSync}} from 'node:fs';\
             test('t',async()=>{{const l=Date.now()+30000;\
             while(!existsSync('../{gate}')&&Date.now()<l){{await new Promise(r=>setTimeout(r,20));}}\
             {verdict}}});// {nonce}\n"
        ),
    )
    .unwrap();
}

pub(super) fn release(r: &Repo) {
    fs::write(r.home.join("release"), "").unwrap();
}

pub(super) fn spawn(r: &Repo, args: &[&str]) -> (Child, Instant) {
    let child = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args([&["status", "--json"][..], args].concat())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    (child, Instant::now())
}

pub(super) fn finish(child: Child) -> (Option<i32>, Value, String) {
    let out = child.wait_with_output().unwrap();
    let v = parse(&String::from_utf8(out.stdout).unwrap()).unwrap();
    (out.status.code(), v, String::from_utf8(out.stderr).unwrap())
}

pub(super) fn after(started: Instant, ms: u64) {
    sleep(Duration::from_millis(ms).saturating_sub(started.elapsed()));
}

pub(super) fn ready() -> Repo {
    let r = Repo::new();
    r.run(&["warmup"], 0);
    r
}

// Proof of bounded work: a selection that stays pending for six seconds.
// At 60 ms a pass this read the store about 14 times a second.
#[test]
fn a_long_pending_wait_polls_about_once_a_second_and_waits_out_its_deadline() {
    let r = ready();
    for i in 0..12 {
        blocked(&r, &format!("b{i}.test.mjs"), "");
    }
    let (child, started) = spawn(&r, &["--wait=6000", "."]);
    let (code, v, stderr) = finish(child);
    let took = started.elapsed();
    release(&r);
    let sel = &v["selection"];
    assert_eq!(code, Some(3), "{sel}");
    assert_eq!(sel["outcome"], "timeout", "{sel}");
    assert_eq!(sel["reason"], "pending", "{sel}");
    assert!(took >= Duration::from_millis(6000), "{took:?}");
    assert!(sel["waitedMs"].as_i64().unwrap() >= 6000, "{sel}");
    let timing = stderr
        .lines()
        .find_map(|l| parse(l).ok().filter(|t| !t["slowStatusCall"].is_null()))
        .unwrap_or_else(|| panic!("no timing record: {stderr}"));
    let reads = timing["slowStatusCall"]["readCount"].as_i64().unwrap();
    assert!(reads <= 20, "{reads} store reads in 6 s: {timing}");
    let pass = r.status(&["--wait=60000", "."], 0);
    assert_eq!(pass["selection"]["result"], "pass");
}

// About 550 ms left, and the result arrives about 100 ms later: the wait must look once
// more before its deadline, not sleep through the tail.
#[test]
fn a_result_in_the_last_second_settles_the_wait() {
    let r = ready();
    blocked(&r, "x.test.mjs", "");
    r.status(&["--wait=100", "x.test.mjs"], 3);
    let (child, started) = spawn(&r, &["--wait=2500", "x.test.mjs"]);
    after(started, 1950);
    release(&r);
    let (code, v, _) = finish(child);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["selection"]["outcome"], "settled");
    assert_eq!(v["selection"]["result"], "pass");
    assert!(started.elapsed() < Duration::from_millis(3000));
}

// The pair: a result after the deadline is no verdict for this wait, and
// the wait neither ends early nor overruns by more than its last pass.
#[test]
fn a_result_after_the_deadline_is_a_timeout_and_a_short_wait_still_settles() {
    let r = ready();
    blocked(&r, "x.test.mjs", "");
    r.status(&["--wait=100", "x.test.mjs"], 3);
    let (child, started) = spawn(&r, &["--wait=1500", "x.test.mjs"]);
    after(started, 1800);
    release(&r);
    let (code, v, _) = finish(child);
    let sel = &v["selection"];
    assert_eq!(code, Some(3), "{sel}");
    assert_eq!(sel["outcome"], "timeout", "{sel}");
    assert_eq!(sel["result"], "none", "{sel}");
    let waited = sel["waitedMs"].as_i64().unwrap();
    assert!((1500..2500).contains(&waited), "{sel}");
    r.status(&["--wait=10000", "x.test.mjs"], 0);
    // Shorter than one period: the first pass and one last pass.
    blocked(&r, "x.test.mjs", "");
    r.status(&["--wait=100", "x.test.mjs"], 3);
    let (child, started) = spawn(&r, &["--wait=900", "x.test.mjs"]);
    after(started, 200);
    release(&r);
    let (code, v, _) = finish(child);
    assert_eq!(code, Some(0), "{v}");
    assert_eq!(v["selection"]["result"], "pass");
}

// A publication of the old key's pass and a re-key between paced passes:
// the old proof is withdrawn, the new key's failure is the verdict.
#[test]
fn a_rekey_between_passes_withdraws_the_old_result() {
    let r = ready();
    blocked(&r, "x.test.mjs", "");
    r.status(&["--wait=100", "x.test.mjs"], 3);
    let (child, started) = spawn(&r, &["--wait=20000", "x.test.mjs"]);
    after(started, 1300);
    fs::write(
        r.root.join("x.test.mjs"),
        "import test from 'node:test';test('t',()=>{throw Error('rekeyed')});\n",
    )
    .unwrap();
    release(&r);
    let (code, v, _) = finish(child);
    let sel = &v["selection"];
    assert_eq!(code, Some(1), "{v}");
    assert_eq!(sel["outcome"], "settled", "{sel}");
    assert_eq!(sel["result"], "fail", "{sel}");
    assert_eq!(v["knownFailures"][0]["summary"], "rekeyed", "{v}");
}

// Results publish throughout the wait, so many cuts move under a pass and
// fail the proof. Refused passes are paced too, and the wait still settles.
// One held file, released at 6 s, keeps the wait past the 5 s slow-call
// record however fast the others run.
#[test]
fn a_moving_cut_is_paced_and_still_settles() {
    let r = ready();
    blocked(&r, "held.test.mjs", "");
    for i in 0..24 {
        fs::write(
            r.root.join(format!("m{i}.test.mjs")),
            format!(
                "import test from 'node:test';\
                 test('t',async()=>{{await new Promise(r=>setTimeout(r,{}));}});\n",
                700 + 150 * (i % 5)
            ),
        )
        .unwrap();
    }
    let (child, started) = spawn(&r, &["--wait=60000", "."]);
    after(started, 6000);
    release(&r);
    let (code, v, stderr) = finish(child);
    let took = started.elapsed();
    let sel = &v["selection"];
    assert_eq!(code, Some(0), "{sel}");
    assert_eq!(sel["result"], "pass", "{sel}");
    assert_eq!(sel["verdict"]["byClass"]["current"], 26, "{sel}");
    assert!(took >= Duration::from_millis(6000), "{took:?}");
    let t = stderr
        .lines()
        .find_map(|l| parse(l).ok().filter(|t| !t["slowStatusCall"].is_null()))
        .unwrap_or_else(|| panic!("no timing record after {took:?}: {stderr}"));
    let reads = t["slowStatusCall"]["readCount"].as_i64().unwrap();
    let bound = 2 * took.as_secs() as i64 + 6;
    assert!(reads <= bound, "{reads} reads in {took:?}: {t}");
}
