//! 032-642: what a wait costs while its files run. A full look reads the row
//! and the results of every test file and builds the whole status report. It
//! came once a second, also when nothing could have ended the wait.
use super::{
    boundary::spawn_via,
    pace::{armed, blocked_on, finish, ready, release, spawn},
    relay::{Call, REFRESH, Relay, STATUS},
};
use squeal_json::{Value, object, to_string};
use std::{
    fs,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::sleep,
    time::{Duration, Instant},
};

/// Each full look begins with one of these two calls.
fn full(c: &Call) -> bool {
    [STATUS, REFRESH].contains(&c.tag)
}

fn at(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

#[test]
fn a_wait_makes_no_full_look_while_its_file_runs_and_hears_of_the_end_soon() {
    let r = ready();
    armed(&r);
    let relay = Relay::new(&r, |_| false);
    let (child, _) = spawn_via(&r, &relay, &["--wait=60000", "x.test.mjs"]);
    sleep(at(5200));
    release(&r);
    let released = relay.elapsed();
    let (code, v, stderr) = finish(child);
    let ended = relay.elapsed();
    relay.drain();
    let why = format!(
        "released at {released:?}, ended at {ended:?}, calls:{}\n{stderr}\n{v}",
        relay.timeline()
    );
    assert_eq!(code, Some(0), "{why}");
    assert_eq!(v["selection"]["outcome"], "settled", "{why}");
    let calls = relay.calls();
    let during = calls
        .iter()
        .filter(|c| full(c) && c.at > at(1500) && c.at < released);
    assert_eq!(during.count(), 0, "{why}");
    // The first small question that hears of the end leads to a full look. In
    // the moment after a run the answer is `null`: the daemon looks at the
    // files, and the wait asks again soon.
    let says = |c: &Call, v: &str| c.reply.contains(&format!("\"holding\":{v}"));
    let heard = |c: &Call| says(c, "false") || c.at > released && says(c, "null");
    let mut rest = calls.iter().skip_while(|c| !heard(c));
    let first = rest.next().unwrap_or_else(|| panic!("{why}"));
    assert!(first.at > released, "{why}");
    let mut next = rest.next();
    if says(first, "null") {
        while next.is_some_and(|c| says(c, "null")) {
            next = rest.next();
        }
        // This one hears of the end, so the next one is full here too.
        if next.is_some_and(|c| says(c, "false")) {
            next = rest.next();
        }
    }
    assert!(next.is_some_and(full), "{why}");
}

/// A cheap look says only that nothing ended. All else needs a full one.
#[test]
fn a_new_edit_during_the_wait_is_seen_by_a_full_look() {
    let r = ready();
    armed(&r);
    let relay = Relay::new(&r, |_| false);
    let (child, _) = spawn_via(&r, &relay, &["--wait=60000", "x.test.mjs"]);
    sleep(at(2500));
    let edited = relay.elapsed();
    fs::write(
        r.root.join("x.test.mjs"),
        "import test from 'node:test';test('t',()=>{throw Error('new')});\n",
    )
    .unwrap();
    let (code, v, stderr) = finish(child);
    relay.drain();
    release(&r);
    let why = format!(
        "edited at {edited:?}, calls:{}\n{stderr}\n{v}",
        relay.timeline()
    );
    assert_eq!(code, Some(1), "{why}");
    assert_eq!(v["selection"]["result"], "fail", "{why}");
    let looks = relay.calls();
    assert!(looks.iter().any(|c| full(c) && c.at > edited), "{why}");
}

/// A hold is a stored row that the daemon can hear of later than the wait.
#[test]
fn a_hold_ends_a_wait_whose_file_still_runs() {
    let r = ready();
    armed(&r);
    let relay = Relay::new(&r, |_| false);
    let (child, _) = spawn_via(&r, &relay, &["--wait=60000", "x.test.mjs"]);
    sleep(at(2500));
    let db = rusqlite::Connection::open(r.root.join(".git/squeal/store.sqlite")).unwrap();
    db.busy_timeout(at(5000)).unwrap();
    let id = squeal_store::layout::worktree_id_for(&r.root).unwrap();
    let held = object! {"v"=>1,"entries"=>vec![object!{
        "command"=>"c","token"=>"t","since"=>1,"until"=>9_000_000_000_000_i64,
        "child"=>Value::Null,"wrapper"=>Value::Null,"placement"=>"p","remoteMachineId"=>"m"
    }]};
    let row = (format!("command-hold:{id}"), to_string(&held));
    db.execute("INSERT INTO meta VALUES (?,?)", row).unwrap();
    let began = relay.elapsed();
    let (code, v, stderr) = finish(child);
    let took = relay.elapsed() - began;
    relay.drain();
    release(&r);
    let why = format!("calls:{}\n{stderr}\n{v}", relay.timeline());
    assert_eq!(code, Some(3), "{why}");
    assert_eq!(v["selection"]["outcome"], "on-hold", "{why}");
    assert!(took < at(10_000), "{took:?} {why}");
}

/// Other results can disturb every look, and then the wait has not yet asked
/// for all it will. It leaves out no look, but still hears of the end.
#[test]
fn a_wait_whose_looks_are_disturbed_hears_of_the_end_too() {
    let r = ready();
    armed(&r);
    let calm = Arc::new(AtomicBool::new(false));
    let seen = calm.clone();
    let relay = Relay::new(&r, move |s| {
        s.checkpoint == 2 && !seen.load(Ordering::Acquire)
    });
    let (child, _) = spawn_via(&r, &relay, &["--wait=60000", "x.test.mjs"]);
    sleep(at(4200));
    let released = relay.elapsed();
    let before = asked(&relay);
    calm.store(true, Ordering::Release);
    release(&r);
    let (code, v, stderr) = finish(child);
    let why = format!(
        "released at {released:?}, calls:{}\n{stderr}\n{v}",
        relay.timeline()
    );
    assert_eq!(code, Some(0), "{why}");
    assert!(before > 0, "{why}");
    let calls = relay.calls();
    let looks = calls.iter().filter(|c| full(c) && c.at < released).count();
    assert!(looks >= 4, "{looks} looks: {why}");
}

fn asked(relay: &Relay) -> usize {
    let calls = relay.calls();
    calls
        .iter()
        .filter(|c| c.body.contains("\"holding\""))
        .count()
}

/// An upgrade in progress: the wait looks in full as often as before.
#[test]
fn a_daemon_that_does_not_know_the_question_gets_full_looks() {
    let r = ready();
    armed(&r);
    let relay = Relay::older(&r);
    let (child, _) = spawn_via(&r, &relay, &["--wait=60000", "x.test.mjs"]);
    sleep(at(5200));
    release(&r);
    let released = relay.elapsed();
    let (code, v, stderr) = finish(child);
    let why = format!(
        "released at {released:?}, calls:{}\n{stderr}\n{v}",
        relay.timeline()
    );
    assert_eq!(code, Some(0), "{why}");
    assert_eq!(stderr.matches("squeal status:").count(), 0, "{why}");
    let calls = relay.calls();
    let looks = calls.iter().filter(|c| full(c) && c.at < released).count();
    assert!((4..=7).contains(&looks), "{looks} looks: {why}");
}

/// Both hear of the end by their own question, and no one's look is stolen.
#[test]
fn two_waits_for_the_same_file_both_end_with_its_result() {
    let r = ready();
    armed(&r);
    let relays = [Relay::new(&r, |_| false), Relay::new(&r, |_| false)];
    let waits = relays.each_ref().map(|relay| {
        let args = ["--wait=60000", "x.test.mjs"];
        spawn_via(&r, relay, &args).0
    });
    sleep(at(3000));
    release(&r);
    for (relay, child) in relays.iter().zip(waits) {
        let (code, v, stderr) = finish(child);
        let why = format!("calls:{}\n{stderr}\n{v}", relay.timeline());
        assert_eq!(code, Some(0), "{why}");
        assert_eq!(v["selection"]["outcome"], "settled", "{why}");
        assert!(asked(relay) > 5, "{why}");
    }
}

/// One question names 32 files. When those have run and others have not, a
/// full look finds the others, and the wait goes on with them.
#[test]
fn a_wait_for_more_files_than_one_question_names_ends_after_the_last() {
    let r = ready();
    let early = |i: usize| !i.is_multiple_of(9);
    for i in 0..45 {
        let gate = if early(i) { "early" } else { "late" };
        blocked_on(&r, &format!("b{i:02}.test.mjs"), "", gate);
    }
    fs::write(r.home.join("early"), "").unwrap();
    let relay = Relay::new(&r, |_| false);
    let (child, _) = spawn_via(&r, &relay, &["--wait=60000", "."]);
    sleep(at(6000));
    fs::write(r.home.join("late"), "").unwrap();
    let released = relay.elapsed();
    let (code, v, stderr) = finish(child);
    let ended = relay.elapsed();
    let why = format!(
        "released at {released:?}, calls:{}\n{stderr}\n{v}",
        relay.timeline()
    );
    assert_eq!(code, Some(0), "{why}");
    assert!(ended > released, "{why}");
    let sel = &v["selection"];
    assert_eq!(
        sel["verdict"]["byClass"]["current"],
        Value::Int(46),
        "{why}"
    );
    assert!(asked(&relay) > 5, "{why}");
}

/// The answers of a wait at 2.5 s whose daemon `leaves`, and how long it took.
fn left(leaves: impl FnOnce(&super::Repo)) -> (Option<i32>, Value, String, Duration) {
    let r = ready();
    armed(&r);
    let (child, _) = spawn(&r, &["--wait=9000", "x.test.mjs"]);
    let began = Instant::now();
    sleep(at(2500));
    leaves(&r);
    let (code, v, stderr) = finish(child);
    release(&r);
    (code, v, stderr, began.elapsed())
}

/// The wait is bound to the daemon it began with, as before this row.
#[test]
fn a_daemon_that_stops_or_is_replaced_ends_the_wait_by_its_deadline_without_a_verdict() {
    let stops = |r: &super::Repo| r.stop();
    let restarts = |r: &super::Repo| {
        r.stop();
        r.run(&["start"], 0);
    };
    for (code, v, stderr, took) in [left(stops), left(restarts)] {
        let why = format!("{took:?} {stderr}\n{v}");
        assert_eq!(code, Some(3), "{why}");
        assert_eq!(v["selection"]["result"], "none", "{why}");
        assert!(took < at(11_000), "{why}");
        assert!(!stderr.contains("panicked"), "{why}");
    }
}
