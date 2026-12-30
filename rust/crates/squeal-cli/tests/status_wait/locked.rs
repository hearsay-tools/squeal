//! 032-1207, found in its second review: a read that waits for a locked store
//! is a pause too. A proof from before it says nothing of what came meanwhile.
use super::{
    Repo,
    boundary::spawn_via,
    kept::{PASSED, RUNS, WAIT, ms, state},
    late::{ends_early, linted, signal},
    pace::{blocked, finish, release},
    relay::{Relay, STATUS, Seen},
};
use squeal_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Child,
    thread::sleep,
    time::Instant,
};

/// Holds SQLite's pending byte of each store from `arm` to `unlock`, but no
/// longer than so many seconds: no new connection can read the stores.
const LOCKER: &str = r"
import fcntl, pathlib, sys, time
name, secs, *stores = sys.argv[1:]
def file(step): return pathlib.Path('..', name + step)
def wait(step, secs):
    until = time.monotonic() + secs
    while not file(step).exists() and time.monotonic() < until: time.sleep(.001)
files = [open('.git/squeal/' + s, 'r+b') for s in stores]
wait('arm', 15)
for f in files: fcntl.lockf(f, fcntl.LOCK_EX, 1, 1073741824)
file('locked').touch()
wait('unlock', float(secs))
";

struct Lock {
    at: PathBuf,
    child: Child,
}

impl Lock {
    fn new(r: &Repo, name: &str, stores: &[&str], secs: u64) -> Self {
        let secs = secs.to_string();
        let args = ["-c", LOCKER, name, &secs];
        let child = r.cmd("python3").args(args).args(stores).spawn().unwrap();
        let at = r.home.join(name);
        Self { at, child }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::write(self.at.with_extension("unlock"), "");
        let _ = self.child.wait();
    }
}

/// Comes back once the stores are locked.
fn lock(at: &Path) {
    fs::write(at.with_extension("arm"), "").unwrap();
    let end = Instant::now() + ms(1000);
    while !at.with_extension("locked").exists() && Instant::now() < end {
        sleep(ms(1));
    }
}

/// A wait whose proof after `from` ms comes back to a locked `store`. The lock
/// goes 225 ms later, `meanwhile` comes in between.
fn wait(
    (r, daemon): (&Repo, &Child),
    store: &str,
    from: u64,
    args: &[&str],
    meanwhile: impl FnOnce(),
) -> (Option<i32>, Value, String, usize) {
    let locker = Lock::new(r, "proof.", &[store], 15);
    let at = locker.at.clone();
    let locked = at.with_extension("locked");
    let relay = Relay::new(r, move |s: &Seen| {
        let armed = at.with_extension("arm").exists();
        if s.tag == STATUS && !armed {
            sleep(ms(850));
        }
        if s.checkpoint == 2 && s.pass >= ms(from) && !armed {
            lock(&at);
        }
        false
    });
    let (mut child, start) = spawn_via(r, &relay, args);
    while !locked.exists() && start.elapsed() < ms(5000) {
        sleep(ms(2));
    }
    sleep(ms(65));
    assert!(child.try_wait().unwrap().is_none(), "it did not wait");
    meanwhile();
    sleep(ms(160));
    drop(locker);
    let before = relay.calls().len();
    let (code, v, text) = finish(child);
    // A stopped daemon would hold the calls that the relay waits for.
    signal("-CONT", daemon.id());
    relay.drain();
    let calls = relay.calls();
    let later = calls[before..].iter();
    let proofs = later.filter(|c| c.checkpoint_proof() && c.success());
    let why = format!("calls:{}\n{text}\n{v}", relay.timeline());
    (code, v, why, proofs.count())
}

/// The daemon stalls, so that only a new look tells of `change`.
fn stalled(
    (r, mut daemon): (Repo, Child),
    (store, from): (&str, u64),
    path: &str,
    change: impl FnOnce(&Repo),
) {
    let (code, v, why, _) = wait((&r, &daemon), store, from, &["--wait=2490", path], || {
        signal("-STOP", daemon.id());
        change(&r);
    });
    r.stop();
    assert!(daemon.wait().unwrap().success());
    assert_eq!(code, Some(3), "{why}");
    assert_eq!(v["selection"]["result"], "none", "{why}");
    assert_eq!(v["selection"]["reason"], "unsynced", "{why}");
}

fn fails(r: &Repo) {
    let test = "import test from 'node:test';test('red',()=>{throw Error('new red')});";
    fs::write(r.root.join(RUNS), test).unwrap();
}

const LINT: (&str, u64) = ("lint.sqlite", 900);

#[test]
fn an_edit_in_a_named_folder_during_a_locked_lint_read_is_no_pass() {
    if let Some(repo) = linted() {
        stalled(repo, LINT, ".", fails);
    }
}

#[test]
fn a_named_file_deleted_during_a_locked_lint_read_is_no_pass() {
    if let Some(repo) = linted() {
        stalled(repo, LINT, RUNS, |r| {
            fs::remove_file(r.root.join(RUNS)).unwrap();
        });
    }
}

// Nothing changed, so the look after the lock proves the pass again.
#[test]
fn a_locked_lint_read_with_time_left_still_gives_the_pass() {
    let Some((r, mut daemon)) = linted() else {
        return;
    };
    let (store, from) = LINT;
    let (code, v, why, proofs) = wait((&r, &daemon), store, from, &["--wait=4000", RUNS], || ());
    r.stop();
    assert!(daemon.wait().unwrap().success());
    assert_eq!(code, Some(0), "{why}");
    assert!(proofs > 0, "no proof after the lock: {why}");
    assert_eq!(v["selection"]["lint"]["files"][0]["path"], RUNS, "{why}");
}

// The read of the marker behind the proof waited for the store and then took
// the proof from before for good.
#[test]
fn an_edit_while_the_main_store_is_locked_behind_the_proof_is_no_pass() {
    let r = Repo::new();
    let put = |path: &str, text: &str| fs::write(r.root.join(path), text).unwrap();
    put(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false}}"#,
    );
    put(RUNS, "import test from 'node:test'; test('pass',()=>{});");
    let daemon = r.start();
    r.status(&[RUNS, "--wait=15000"], 0);
    stalled((r, daemon), ("store.sqlite", 0), RUNS, fails);
}

/// As [`linted`], but its test fails and another one runs.
fn failed() -> Option<(Repo, Child)> {
    let (r, daemon) = linted()?;
    fails(&r);
    r.status(&["--wait=10000", RUNS], 1);
    blocked(&r, PASSED, "");
    r.status(&["--wait=300", PASSED], 3);
    r.status(&["--wait=5000", RUNS], 1);
    Some((r, daemon))
}

/// An answer in time, that is all of the cut with the failure: its revision,
/// its files and its failures, but no verdict.
fn whole(v: &Value, code: Option<i32>, why: &str) {
    let sel = &v["selection"];
    assert_eq!(code, Some(3), "{why}");
    assert_eq!(v["available"].as_bool(), Some(true), "{why}");
    assert_eq!(sel["result"], "none", "{why}");
    assert_eq!(sel["reason"], "unsynced", "{why}");
    assert_eq!(state(sel, RUNS)["verdict"], "fail", "{why}");
    assert_eq!(sel["verdict"]["failures"]["tests"], 1, "{why}");
    assert!(v["revision"].as_i64() > Some(0), "{why}");
    assert_eq!(sel["verdict"]["revision"], v["revision"], "{why}");
    assert!(why.contains("known failures 1"), "{why}");
    assert!(why.contains("the last look that finished"), "{why}");
}

/// The stores are locked for `secs` after the last look, over the deadline.
/// Each of the two reads there waited 5 s. The first one gave up, and what it
/// lacked stood as zeros beside the files that the second one found.
fn locked_at_the_deadline(stores: &[&str], secs: u64) {
    let Some((r, mut daemon)) = failed() else {
        return;
    };
    let locker = Lock::new(&r, "end.", stores, secs);
    let relay = ends_early(&r);
    let limit = format!("--wait={WAIT}");
    let (child, start) = spawn_via(&r, &relay, &[&limit, RUNS, PASSED]);
    sleep(ms(WAIT - 120).saturating_sub(start.elapsed()));
    lock(&locker.at);
    let locked = start.elapsed();
    let (code, v, text) = finish(child);
    let took = start.elapsed();
    drop(locker);
    release(&r);
    relay.drain();
    r.stop();
    assert!(daemon.wait().unwrap().success());
    let why = format!(
        "{locked:?} {took:?} calls:{}\n{text}\n{v}",
        relay.timeline()
    );
    assert!(locked < ms(WAIT), "{why}");
    whole(&v, code, &why);
    assert!(took >= ms(WAIT) && took < ms(WAIT + 1500), "{why}");
}

const MAIN: &str = "store.sqlite";

#[test]
fn a_main_store_locked_over_the_deadline_makes_up_no_zeros() {
    locked_at_the_deadline(&[MAIN], 8);
}

#[test]
fn both_stores_locked_over_the_deadline_make_up_no_zeros() {
    locked_at_the_deadline(&[MAIN, LINT.0], 8);
}

#[test]
fn a_main_store_locked_for_long_does_not_hold_the_answer() {
    locked_at_the_deadline(&[MAIN], 12);
}

// The lint read behind the failure takes all that is left of the wait. The
// main store is locked meanwhile.
#[test]
fn a_failure_behind_two_locked_stores_stays_whole_without_a_verdict() {
    let Some((r, mut daemon)) = failed() else {
        return;
    };
    let lint = Lock::new(&r, "lint.", &[LINT.0], 8);
    let main = Lock::new(&r, "main.", &[MAIN], 8);
    let at = lint.at.clone();
    let relay = Relay::new(&r, move |s: &Seen| {
        if s.checkpoint == 2 && !at.with_extension("arm").exists() {
            lock(&at);
        }
        false
    });
    let (child, start) = spawn_via(&r, &relay, &["--wait=900", RUNS]);
    while !lint.at.with_extension("locked").exists() && start.elapsed() < ms(5000) {
        sleep(ms(2));
    }
    sleep(ms(100));
    lock(&main.at);
    let locked = start.elapsed();
    let (code, v, text) = finish(child);
    let took = start.elapsed();
    drop((lint, main));
    release(&r);
    relay.drain();
    r.stop();
    assert!(daemon.wait().unwrap().success());
    let why = format!(
        "{locked:?} {took:?} calls:{}\n{text}\n{v}",
        relay.timeline()
    );
    assert!(locked < ms(900), "{why}");
    whole(&v, code, &why);
    assert!(took >= ms(900) && took < ms(2400), "{why}");
}
