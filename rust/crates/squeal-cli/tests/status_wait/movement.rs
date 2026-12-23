//! Cuts that move under their own pass (beta.5 R6, 032-348). The relay
//! flips `pending` in a chosen pass's proof checkpoint, so its before and
//! proof disagree as when a result publishes mid-pass, and adds 70 ms to
//! every plain `Status`. The file itself passed long before the wait, so a
//! wait that settled on a moved cut, or on its stored rows alone, would
//! print a pass. Each pass is one `Status` or `Refresh` call.
use super::{
    Repo,
    boundary::{SLOW, assert_fresh_cut, spawn_via},
    pace::{finish, ready},
    relay::{REFRESH, Relay, STATUS, Seen},
};
use squeal_json::{Value, parse};
use std::{fs, thread::sleep, time::Duration};

fn passing() -> Repo {
    let r = ready();
    fs::write(
        r.root.join("x.test.mjs"),
        "import test from 'node:test';test('t',()=>{});\n",
    )
    .unwrap();
    r.status(&["--wait=10000", "x.test.mjs"], 0);
    r
}

/// 70 ms on a plain `Status`, `refresh` on a `Refresh`; a proof is moved
/// when its pass's call arrived inside `moving`.
fn relay(r: &Repo, refresh: Duration, moving: std::ops::Range<u64>) -> Relay {
    Relay::new(r, move |s: &Seen| {
        match s.tag {
            STATUS => sleep(SLOW),
            REFRESH => sleep(refresh),
            _ => (),
        }
        s.checkpoint == 2 && moving.contains(&(s.pass.as_millis() as u64))
    })
}

fn passes(relay: &Relay) -> usize {
    let calls = relay.calls();
    calls
        .iter()
        .filter(|c| c.tag == STATUS || c.tag == REFRESH)
        .count()
}

fn wait(r: &Repo, relay: &Relay, ms: u64) -> (Option<i32>, Value, String) {
    let (child, _) = spawn_via(r, relay, &[&format!("--wait={ms}"), "x.test.mjs"]);
    let (code, v, stderr) = finish(child);
    relay.drain();
    let why = format!("calls:{}\n{stderr}\n{v}", relay.timeline());
    relay.assert_exercised(&why);
    let calls = relay.calls();
    let checkpoints: Vec<_> = calls
        .iter()
        .filter(|c| c.plain_checkpoint() && c.success())
        .collect();
    let [before, proof, ..] = checkpoints.as_slice() else {
        panic!("no moved pair: {why}")
    };
    assert!(
        calls.iter().any(|c| c.tag == REFRESH && c.success()),
        "no Refresh answer: {why}"
    );
    assert!(
        calls
            .iter()
            .any(|c| c.tag == STATUS && c.success() && c.took >= Some(SLOW)),
        "no delayed Status answer: {why}"
    );
    assert!(
        before.checkpoint == 1 && proof.checkpoint_proof() && proof.moved,
        "first proof did not move: {why}"
    );
    let pending = |text: &str| parse(text).unwrap()[3]["pending"].as_bool().unwrap();
    assert_ne!(
        pending(&before.reply),
        pending(&proof.reply),
        "proof unchanged: {why}"
    );
    if code == Some(0) {
        assert!(
            !checkpoints.last().unwrap().moved,
            "no later fresh proof: {why}"
        );
    }
    (code, v, why)
}

// Every pass moves, the penultimate and the last included: no verdict, the
// stored pass notwithstanding, at most two passes a second, and no pass
// past the deadline.
#[test]
fn a_cut_moving_on_every_read_to_the_deadline_is_no_verdict() {
    let r = passing();
    let relay = relay(&r, Duration::ZERO, 0..u64::MAX);
    let (code, v, why) = wait(&r, &relay, 2500);
    let sel = &v["selection"];
    assert_eq!(code, Some(3), "{why}");
    assert_eq!(sel["outcome"], "timeout", "{why}");
    assert_eq!(sel["result"], "none", "{why}");
    let waited = sel["waitedMs"].as_i64().unwrap();
    assert!((2500..2750).contains(&waited), "{why}");
    let calls = relay.calls();
    // The deadline can expire the last proof before the daemon answers it.
    let last = calls
        .iter()
        .rev()
        .find(|c| c.checkpoint_proof() && c.success())
        .unwrap();
    assert!(last.moved, "the last answered proof moved: {why}");
    assert!(
        passes(&relay) <= 2 * 3 + 2,
        "{} passes: {why}",
        passes(&relay)
    );
}

// The cut stops moving with more than a pass left: a fresh pass, not the
// moved one, settles before the deadline.
#[test]
fn a_cut_that_stops_moving_in_time_settles_on_a_fresh_read() {
    let r = passing();
    let relay = relay(&r, Duration::ZERO, 0..1500);
    let (code, v, why) = wait(&r, &relay, 2500);
    let sel = &v["selection"];
    assert_eq!(code, Some(0), "{why}");
    assert_eq!(sel["outcome"], "settled", "{why}");
    assert_eq!(sel["result"], "pass", "{why}");
    assert!(sel["waitedMs"].as_i64().unwrap() < 2500, "{why}");
    assert_fresh_cut(&relay, &why);
    assert!(
        passes(&relay) <= 2 * 3 + 2,
        "{} passes: {why}",
        passes(&relay)
    );
}

// A first refresh that takes most of a short wait and whose cut moves: the
// one plain pass left still has budget for its 70 ms call. R5 counted only
// the refresh pass's other work and started it with about 40 ms left.
#[test]
fn an_expensive_first_refresh_that_moves_still_leaves_a_whole_plain_pass() {
    let r = passing();
    let relay = relay(&r, Duration::from_millis(600), 0..300);
    let (code, v, why) = wait(&r, &relay, 900);
    let sel = &v["selection"];
    assert_eq!(code, Some(0), "{why}");
    assert_eq!(sel["outcome"], "settled", "{why}");
    assert_eq!(sel["result"], "pass", "{why}");
    assert!(sel["waitedMs"].as_i64().unwrap() < 900, "{why}");
    assert_fresh_cut(&relay, &why);
}
