//! A wait the agent asked for polls once a second (011 C6, row 011-42),
//! and still looks once more just before its deadline (beta.5 R5 W1, W2).
mod publication;
use super::Repo;
use squeal_json::{Value, parse};
use std::{
    fs,
    process::{Child, Stdio},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    thread::{self, sleep},
    time::{Duration, Instant},
};

/// Each test file runs until `../release` exists, then `verdict`. A new
/// nonce each time: identical content would keep the earlier key's result.
pub(super) fn blocked(r: &Repo, name: &str, verdict: &str) {
    blocked_on(r, name, verdict, "release");
}

/// As [`blocked`], released by its own `../<gate>` file.
pub(super) fn blocked_on(r: &Repo, name: &str, verdict: &str, gate: &str) {
    gated(r, name, gate, "", verdict);
}

fn gated(r: &Repo, name: &str, gate: &str, entry: &str, verdict: &str) {
    let path = r.home.join(gate);
    if path.try_exists().unwrap() {
        fs::remove_file(path).unwrap();
    }
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    fs::write(
        r.root.join(name),
        format!(
            "import test from 'node:test';import {{existsSync,writeFileSync}} from 'node:fs';\
             test('t',async()=>{{{entry}const l=Date.now()+30000;\
             while(!existsSync('../{gate}')&&Date.now()<l){{await new Promise(r=>setTimeout(r,20));}}\
             {verdict}}});// {nonce}\n"
        ),
    )
    .unwrap();
}

/// The primer asks for this edit. Only the new body can prove it is
/// waiting on our gate. Keep all signals outside the watched root.
pub(super) fn armed(r: &Repo) -> Instant {
    let entered = r.home.join("entered");
    for path in [&entered, &r.home.join("consumed")] {
        if path.try_exists().unwrap() {
            fs::remove_file(path).unwrap();
        }
    }
    gated(
        r,
        "x.test.mjs",
        "release",
        "writeFileSync('../entered','');",
        "if(!existsSync('../release')) throw Error('gate expired');writeFileSync('../consumed','');",
    );
    r.status(&["--wait=100", "x.test.mjs"], 3);
    let by = Instant::now() + Duration::from_secs(10);
    while !entered.try_exists().unwrap() {
        assert!(Instant::now() < by, "no body entry after primer");
        sleep(Duration::from_millis(5));
    }
    Instant::now()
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
    // On a slow Mac the daemon now and then has no answer for the last look.
    let late = cfg!(target_os = "macos") && sel["reason"] == "unsynced";
    assert!(late || sel["reason"] == "pending", "{sel}");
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
    let db = publication::store(&r);
    let old = publication::key(&db, None);
    assert!(publication::passed(&db, &old));
    let entered = armed(&r);
    let key = publication::key(&db, Some("running"));
    assert_ne!(key, old);
    let absent_at = entered.elapsed();
    assert!(!publication::passed(&db, &key));
    let consumed = r.home.join("consumed");
    let exited = AtomicBool::new(false);
    thread::scope(|scope| {
        let observer =
            scope.spawn(|| publication::observe(db, &key, &consumed, entered, absent_at, &exited));
        let before_spawn = entered.elapsed();
        let (child, started) = spawn(&r, &["--wait=2500", "x.test.mjs"]);
        after(started, 1950);
        release(&r);
        let released = entered.elapsed();
        let (code, v, stderr) = finish(child);
        let took = started.elapsed();
        let reaped = entered.elapsed();
        exited.store(true, Ordering::Release);
        let evidence = observer.join().unwrap();
        let sel = &v["selection"];
        let waited = Duration::from_millis(sel["waitedMs"].as_i64().unwrap() as u64);
        let kind = evidence.classify(before_spawn, reaped, waited);
        let why = format!(
            "from body entry: spawn {before_spawn:?}, released {released:?}, {evidence:?}, reaped {reaped:?}, took {took:?}, waited {waited:?}, key {key}: {kind}"
        );
        eprintln!("{why}");
        assert_eq!(code, Some(0), "{why}\n{stderr}\n{v}");
        assert_eq!(sel["outcome"], "settled", "{why}");
        assert_eq!(sel["result"], "pass", "{why}");
        assert!(took < Duration::from_millis(3000), "{why}");
        assert!(
            evidence.consumed_by.is_some() && evidence.present_by.is_some(),
            "{why}"
        );
        assert_eq!(
            publication::key(&publication::store(&r), None),
            key,
            "{why}"
        );
    });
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
    // The command stops when less than one whole millisecond is left, and cuts
    // `waitedMs` down to whole ones: 1499.x ms is the end, and reads 1499.
    assert!((1499..2500).contains(&waited), "{sel}");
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

// Flip just the first failing proof. Rewrite between cuts, before forwarding
// the first plain Status. That call itself can expire: the eventual verdict
// needs a fresh matching pair at the passing revision, never the old failure.
#[test]
fn a_rekey_between_cuts_replaces_a_failure_only_on_a_fresh_cut() {
    use super::{
        boundary::{assert_fresh_cut, cut, spawn_via},
        relay::{Relay, STATUS},
    };
    use std::sync::Arc;

    let r = Arc::new(ready());
    fs::write(
        r.root.join("x.test.mjs"),
        "import test from 'node:test';test('t',()=>{throw Error('withdrawn')});\n",
    )
    .unwrap();
    let failing = r.status(&["--wait=10000", "x.test.mjs"], 1);
    assert_eq!(failing["knownFailures"][0]["summary"], "withdrawn");
    // While it lasts, the file has no result or a pending one (032-984).
    r.looked_again();
    let db = publication::store(&r);
    let old = publication::key(&db, None);
    let writer = Arc::clone(&r);
    let flips = AtomicUsize::new(0);
    let rewrite = AtomicBool::new(true);
    let relay = Relay::new(&r, move |s| {
        if s.tag == STATUS && rewrite.swap(false, Ordering::Relaxed) {
            fs::write(
                writer.root.join("x.test.mjs"),
                "import test from 'node:test';test('t',()=>{});\n",
            )
            .unwrap();
            // Direct to the daemon, not through this relay.
            writer.status(&["--wait=10000", "x.test.mjs"], 0);
        }
        // The proof of the first cut, and the answer about its file alone.
        (s.checkpoint == 2 || s.own) && flips.fetch_add(1, Ordering::Relaxed) < 2
    });
    let (child, _) = spawn_via(&r, &relay, &["--wait=20000", "x.test.mjs"]);
    let (code, v, stderr) = finish(child);
    relay.drain();
    let why = format!("{}\n{stderr}\n{v}", relay.timeline());
    relay.assert_exercised(&why);
    let calls = relay.calls();
    let pairs: Vec<_> = calls.iter().filter(|c| c.plain_checkpoint()).collect();
    let [before, proof, .., _, fresh] = pairs[..] else {
        panic!("{why}")
    };
    assert!(
        before.checkpoint == 1 && proof.checkpoint_proof() && proof.moved,
        "{why}"
    );
    assert!(
        calls
            .iter()
            .find(|c| c.tag == STATUS)
            .is_some_and(|s| s.at > proof.at),
        "{why}"
    );
    let (first, moved) = (cut(before), cut(proof));
    assert_eq!(first[0], failing["revision"], "{why}");
    assert_eq!(first[6], "fail", "{why}");
    assert_ne!(first[4], moved[4], "{why}");
    assert_fresh_cut(&relay, &why);
    let last = cut(fresh);
    assert_ne!(last[0], first[0], "{why}");
    assert_eq!(last[0], v["revision"], "{why}");
    assert_eq!(last[6], "pass", "{why}");
    let new = publication::key(&db, None);
    assert_ne!(old, new, "{why}");
    assert!(publication::passed(&db, &new), "{why}");
    assert_eq!(code, Some(0), "{why}");
    assert_eq!(v["wait"]["result"], "pass", "{why}");
    assert_eq!(v["wait"]["testFiles"][0]["verdict"], "pass", "{why}");
    assert_eq!(v["wait"]["verdict"]["failures"]["tests"], 0, "{why}");
}
