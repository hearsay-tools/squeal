//! Cuts that move under their own pass (beta.5 R6, 032-348). The relay
//! flips `pending` in a chosen pass's proof checkpoint, so its before and
//! proof disagree as when a result publishes mid-pass, and adds 70 ms to
//! every plain `Status`. It moves the daemon's answer about the file itself too:
//! where only others move, the file's result counts (032-1395, `named_proof.rs`).
//! The file passed long before the wait, so a wait that settled on a moved cut, or
//! on its stored rows alone, would print a pass. Each pass is one `Status` or
//! `Refresh` call.
use super::{
    Repo,
    boundary::{SLOW, assert_fresh_cut, spawn_via},
    guard::{db, lookup_only},
    pace::{finish, ready},
    relay::{Call, REFRESH, Relay, STATS, STATUS, Seen},
};
use squeal_json::{Value, parse};
use std::{
    fs,
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    thread::sleep,
    time::Duration,
};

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
        (s.checkpoint == 2 || s.own) && moving.contains(&(s.pass.as_millis() as u64))
    })
}

/// Not one: whether the daemon has a whole list, which is a `Status` directly before the
/// question about the file itself (032-1396). It reads what the daemon last told.
fn passes(relay: &Relay) -> usize {
    let calls = relay.calls();
    let next_own = |n: usize| calls.get(n + 1).is_some_and(|next| next.own());
    let pass = |(n, c): &(usize, &Call)| match c.tag {
        STATUS => !next_own(*n),
        REFRESH => !c.own(),
        _ => false,
    };
    calls.iter().enumerate().filter(pass).count()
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

// 032-632: the 750 ms of the first pass only bound the refresh, whose late
// answer can mean a sleeping remote. After the answer they cut the proof off,
// and a pass without one waited a second before it moved the readers up.
#[test]
fn a_first_pass_whose_refresh_answered_ends_with_its_own_proof() {
    let r = passing();
    let relay = Relay::new(&r, |s: &Seen| {
        match (s.tag, s.checkpoint) {
            (REFRESH, _) => sleep(Duration::from_millis(200)),
            (_, 1) => sleep(Duration::from_millis(700)),
            _ => (),
        }
        false
    });
    let (child, _) = spawn_via(&r, &relay, &["--wait=20000", "x.test.mjs"]);
    let (code, v, stderr) = finish(child);
    relay.drain();
    let why = format!("calls:{}\n{stderr}\n{v}", relay.timeline());
    assert_eq!(code, Some(0), "{why}");
    assert_eq!(v["selection"]["outcome"], "settled", "{why}");
    assert_fresh_cut(&relay, &why);
    assert_eq!(passes(&relay), 1, "{why}");
}

// 032-632: a listing that takes longer than those 750 ms goes on in the
// daemon. The wait asks on at once and joins it, not a second later.
#[test]
fn a_first_refresh_without_an_answer_is_asked_again_at_once() {
    let r = passing();
    let first = AtomicBool::new(true);
    let relay = Relay::new(&r, move |s: &Seen| {
        if s.tag == REFRESH && first.swap(false, Ordering::Relaxed) {
            sleep(Duration::from_millis(900));
        }
        false
    });
    let (child, _) = spawn_via(&r, &relay, &["--wait=20000", "x.test.mjs"]);
    let (code, v, stderr) = finish(child);
    relay.drain();
    let why = format!("calls:{}\n{stderr}\n{v}", relay.timeline());
    assert_eq!(code, Some(0), "{why}");
    assert_eq!(v["selection"]["outcome"], "settled", "{why}");
    assert_fresh_cut(&relay, &why);
    let calls = relay.calls();
    let asked: Vec<_> = calls.iter().filter(|c| c.tag == REFRESH).collect();
    assert_eq!(asked.len(), 2, "{why}");
    // 750 ms of the first and a second's pause are 1750 ms.
    let after = asked[1].at - asked[0].at;
    assert!(after < Duration::from_millis(1500), "{after:?} {why}");
}

/// A wait for a file whose row gets another key in step with it: after each
/// look, before the wait reads the row again to ask a run. From `until` on the
/// row has its own key again.
fn keyed(ms: u64, until: Duration) -> (Option<i32>, Value, Relay, String) {
    let r = lookup_only();
    let key: String = db(&r)
        .query_row("SELECT key FROM test_file_keys", [], |row| row.get(0))
        .unwrap();
    let (path, n) = (r.root.join(".git/squeal/store.sqlite"), AtomicU64::new(0));
    let relay = Relay::new(&r, move |s: &Seen| {
        if s.tag == STATS {
            let n = n.fetch_add(1, Ordering::Relaxed);
            let moved = if s.pass < until {
                format!("{key}-{n}")
            } else {
                key.clone()
            };
            let db = rusqlite::Connection::open(&path).unwrap();
            db.busy_timeout(Duration::from_secs(5)).unwrap();
            let sql = "UPDATE test_file_keys SET key=?1 WHERE key<>?1";
            db.execute(sql, [moved]).unwrap();
        }
        false
    });
    let (child, _) = spawn_via(&r, &relay, &[&format!("--wait={ms}"), "x.test.mjs"]);
    let (code, v, stderr) = finish(child);
    relay.drain();
    let why = format!("calls:{}\n{stderr}\n{v}", relay.timeline());
    (code, v, relay, why)
}

/// 032-1255: the first such movement gets another look at once. After that the
/// wait polls as for any file without a verdict, and ends at its deadline.
#[test]
fn a_row_that_moves_after_each_look_is_polled_to_the_deadline() {
    for ms in [1000, 10_000] {
        let (code, v, relay, why) = keyed(ms, Duration::MAX);
        let sel = &v["selection"];
        assert_eq!(code, Some(3), "{why}");
        assert_eq!(sel["outcome"], "timeout", "{why}");
        assert!(sel["asked"].is_null(), "{why}");
        let waited = sel["waitedMs"].as_i64().unwrap();
        // With less than a millisecond left the wait is over: 999 of 1000.
        let end = ms as i64;
        assert!((end - 1..end + 250).contains(&waited), "{waited} {why}");
        // The most that a named wait plans (`Pace::named`).
        let (looks, most) = (passes(&relay), 2 * ms as usize / 1000 + 4);
        println!("{ms} ms: {waited} ms, {looks} looks");
        assert!(looks <= most, "{looks} looks: {why}");
        let calls = relay.calls();
        // From its reply: on a cold machine the daemon's first answer alone took 700 ms.
        let stats = calls.iter().find(|c| c.tag == STATS).unwrap();
        let first = stats.at + stats.took.unwrap();
        let next = calls.iter().find(|c| c.tag == STATUS && c.at > first);
        let soon = first + Duration::from_millis(500);
        assert!(next.is_some_and(|c| c.at < soon), "{why}");
    }
}

#[test]
fn a_row_that_stops_moving_is_run_and_gets_its_verdict() {
    let (code, v, _, why) = keyed(20_000, Duration::from_millis(2500));
    assert_eq!(code, Some(0), "{why}");
    assert_eq!(v["selection"]["outcome"], "settled", "{why}");
    let asked = v["selection"]["asked"].as_array().unwrap();
    assert_eq!(asked.len(), 1, "{why}");
}
