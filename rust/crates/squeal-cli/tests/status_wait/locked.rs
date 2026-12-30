//! 032-1207, found in its second review: a read that waits for a locked store
//! is a pause too. A proof from before it says nothing of what came meanwhile.
use super::{
    Repo,
    boundary::spawn_via,
    kept::{RUNS, ms},
    late::{linted, signal},
    pace::finish,
    relay::{Relay, STATUS, Seen},
};
use squeal_json::Value;
use std::{fs, process::Child, thread::sleep, time::Instant};

/// Holds SQLite's pending byte from `../arm` to `../unlock`: no new
/// connection can read the store.
const LOCKER: &str = r"
import fcntl, pathlib, sys, time
root = pathlib.Path('..')
until = time.monotonic() + 15
def wait(name):
    while not (root / name).exists() and time.monotonic() < until: time.sleep(.001)
with open(sys.argv[1], 'r+b') as f:
    wait('arm')
    fcntl.lockf(f, fcntl.LOCK_EX, 1, 1073741824)
    (root / 'locked').touch()
    wait('unlock')
";

/// A wait whose proof after `from` ms comes back to a locked `store`. The lock
/// goes 225 ms later, `meanwhile` comes in between.
fn wait(
    (r, daemon): (&Repo, &Child),
    store: &str,
    from: u64,
    args: &[&str],
    meanwhile: impl FnOnce(),
) -> (Option<i32>, Value, String, usize) {
    let mut locker = r
        .cmd("python3")
        .args(["-c", LOCKER, &format!(".git/squeal/{store}")])
        .spawn()
        .unwrap();
    let home = r.home.clone();
    let relay = Relay::new(r, move |s: &Seen| {
        let armed = home.join("arm").exists();
        if s.tag == STATUS && !armed {
            sleep(ms(850));
        }
        if s.checkpoint == 2 && s.pass >= ms(from) && !armed {
            fs::write(home.join("arm"), "").unwrap();
            let end = Instant::now() + ms(1000);
            while !home.join("locked").exists() && Instant::now() < end {
                sleep(ms(1));
            }
        }
        false
    });
    let (mut child, start) = spawn_via(r, &relay, args);
    while !r.home.join("locked").exists() && start.elapsed() < ms(5000) {
        sleep(ms(2));
    }
    sleep(ms(65));
    assert!(child.try_wait().unwrap().is_none(), "it did not wait");
    meanwhile();
    sleep(ms(160));
    fs::write(r.home.join("unlock"), "").unwrap();
    let locked = relay.calls().len();
    let (code, v, text) = finish(child);
    // A stopped daemon would hold the calls that the relay waits for.
    signal("-CONT", daemon.id());
    relay.drain();
    assert!(locker.wait().unwrap().success());
    let calls = relay.calls();
    let later = calls[locked..].iter();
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
