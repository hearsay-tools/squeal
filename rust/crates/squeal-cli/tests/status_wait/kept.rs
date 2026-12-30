//! 032-1207 (issue #132): a wait whose last look proves nothing answered
//! `unsynced`, also when it had proved a list of what still ran. The relay
//! takes the proof away from every look after `FROM`, so that all looks before
//! the deadline fail, and something happens in between.
use super::{
    Repo,
    boundary::spawn_via,
    pace::{blocked, finish, release},
    relay::{Relay, Seen},
};
use squeal_json::Value;
use std::{
    fs,
    thread::sleep,
    time::{Duration, Instant},
};

const WAIT: u64 = 6000;
const FROM: Duration = Duration::from_millis(2000);
const PASSED: &str = "a.test.mjs";
const RUNS: &str = "x.test.mjs";

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// Two tests declare `data.txt`. One has passed, the other one runs until it
/// is released, then `verdict`.
fn reader(verdict: &str) -> Repo {
    let r = Repo::new();
    fs::write(
        r.root.join("squeal.config.json"),
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],
            "inputs":{"*.test.mjs":["*.txt"]},"coverage":{"enabled":false}}"#,
    )
    .unwrap();
    fs::write(r.root.join("data.txt"), "old").unwrap();
    fs::write(
        r.root.join(PASSED),
        "import test from 'node:test';test('a',()=>{});\n",
    )
    .unwrap();
    r.run(&["warmup"], 0);
    blocked(&r, RUNS, verdict);
    r.status(&["--wait=300", RUNS], 3);
    r.status(&["--wait=10000", PASSED], 0);
    r
}

fn moving(r: &Repo) -> Relay {
    Relay::new(r, |s: &Seen| s.checkpoint == 2 && s.pass >= FROM)
}

/// One wait for what `data.txt` selects, with `meanwhile` after its last proof.
fn wait(r: &Repo, relay: &Relay, meanwhile: impl FnOnce()) -> (Value, String) {
    let (child, started) = spawn_via(r, relay, &[&format!("--wait={WAIT}"), "data.txt"]);
    sleep((FROM + ms(200)).saturating_sub(started.elapsed()));
    meanwhile();
    let (code, v, text) = finish(child);
    let took = started.elapsed();
    relay.drain();
    let why = format!("calls:{}\n{text}\n{v}", relay.timeline());
    let sel = v["selection"].clone();
    assert_eq!(code, Some(3), "{why}");
    assert_eq!(sel["outcome"], "timeout", "{why}");
    assert_eq!(sel["result"], "none", "{why}");
    // No longer than asked, but for the time to print.
    assert!(took >= ms(WAIT) && took < ms(WAIT + 1500), "{took:?} {why}");
    (sel, why)
}

fn state<'a>(sel: &'a Value, path: &str) -> &'a Value {
    let files = sel["testFiles"].as_array().unwrap();
    files.iter().find(|f| f["path"] == path).unwrap()
}

fn proved_earlier(sel: &Value, why: &str) {
    assert_eq!(sel["reason"], "pending", "{why}");
    assert_eq!(sel["complete"].as_bool(), Some(true), "{why}");
    assert_eq!(sel["verdict"]["byClass"]["current"], 1, "{why}");
    assert_eq!(sel["verdict"]["byClass"]["pending"], 1, "{why}");
    assert_eq!(state(sel, PASSED)["verdict"], "pass", "{why}");
    assert_eq!(state(sel, RUNS)["state"], "pending", "{why}");
    assert!(
        why.contains("the last look that finished"),
        "no time of the proof: {why}"
    );
}

fn proofs(relay: &Relay, moved: bool) -> usize {
    let calls = relay.calls();
    let one = calls
        .iter()
        .filter(|c| c.checkpoint_proof() && c.success() && c.moved == moved);
    one.count()
}

#[test]
fn a_last_look_that_moves_does_not_lose_the_proved_list() {
    let r = reader("");
    let relay = moving(&r);
    let (sel, why) = wait(&r, &relay, || ());
    release(&r);
    assert!(
        proofs(&relay, false) > 0 && proofs(&relay, true) > 0,
        "{why}"
    );
    proved_earlier(&sel, &why);
}

// As in run 52729409138: the proof itself runs into the deadline.
#[test]
fn a_last_proof_past_the_deadline_does_not_lose_the_proved_list() {
    let r = reader("");
    let began = Instant::now();
    let relay = Relay::new(&r, move |s: &Seen| {
        if s.checkpoint == 2 && s.pass >= FROM {
            sleep(ms(WAIT + 300).saturating_sub(began.elapsed()));
        }
        false
    });
    let (sel, why) = wait(&r, &relay, || ());
    release(&r);
    proved_earlier(&sel, &why);
}

#[test]
fn a_wait_that_proved_nothing_stays_unsynced() {
    let r = reader("");
    let relay = Relay::new(&r, |s: &Seen| s.checkpoint == 2);
    let (sel, why) = wait(&r, &relay, || ());
    release(&r);
    assert_eq!(sel["reason"], "unsynced", "{why}");
    assert_eq!(sel["complete"].as_bool(), Some(false), "{why}");
    assert!(!why.contains("the last look that finished"), "{why}");
}

/// The proved list says that it still runs. The store knows better.
#[test]
fn a_failure_after_the_last_proof_is_not_left_out() {
    let r = reader("throw Error('late')");
    let relay = moving(&r);
    let (sel, why) = wait(&r, &relay, || release(&r));
    assert!(proofs(&relay, false) > 0, "{why}");
    assert_eq!(sel["reason"], "unsynced", "{why}");
    assert_eq!(state(&sel, RUNS)["verdict"], "fail", "{why}");
    assert_eq!(sel["verdict"]["failures"]["tests"], 1, "{why}");
}

/// A pass that no look proved is no pass, and the list stays as it was.
#[test]
fn a_pass_after_the_last_proof_is_no_verdict() {
    let r = reader("");
    let relay = moving(&r);
    let (sel, why) = wait(&r, &relay, || release(&r));
    proved_earlier(&sel, &why);
}

#[test]
fn an_edit_after_the_last_proof_is_not_hidden() {
    let r = reader("");
    let before = r.status(&["data.txt"], 3)["revision"].as_i64().unwrap();
    let relay = moving(&r);
    let (sel, why) = wait(&r, &relay, || {
        fs::write(r.root.join("data.txt"), "new").unwrap();
        // The daemon can take the edit up only once its run is over.
        release(&r);
    });
    assert_eq!(sel["reason"], "unsynced", "{why}");
    assert!(
        sel["verdict"]["revision"].as_i64().unwrap() > before,
        "{why}"
    );
}

/// The same files under another commit: what was proved is still so.
#[test]
fn a_commit_after_the_last_proof_gives_no_verdict() {
    let r = reader("");
    let relay = moving(&r);
    let (sel, why) = wait(&r, &relay, || {
        for args in [
            &["add", "-A", "."][..],
            &[
                "-c",
                "user.name=T",
                "-c",
                "user.email=t@example.org",
                "commit",
                "-qm",
                "later",
            ],
        ] {
            assert!(r.cmd("git").args(args).status().unwrap().success());
        }
    });
    release(&r);
    proved_earlier(&sel, &why);
}

#[test]
fn a_daemon_that_restarts_after_the_last_proof_ends_what_it_proved() {
    let r = reader("");
    let relay = moving(&r);
    let mut daemon = None;
    let (sel, why) = wait(&r, &relay, || {
        r.stop();
        let end = Instant::now() + ms(3000);
        while Instant::now() < end && r.layout().is_some_and(|s| listens(&s)) {
            sleep(ms(20));
        }
        daemon = Some(r.start());
    });
    release(&r);
    assert_eq!(sel["reason"], "unsynced", "{why}");
    assert!(!why.contains("the last look that finished"), "{why}");
    r.stop();
    assert!(daemon.unwrap().wait().unwrap().success());
}

fn listens(s: &squeal_daemon::scratch::Scratch) -> bool {
    squeal_daemon::socket::ping(s, Instant::now() + ms(200)).is_ok()
}
