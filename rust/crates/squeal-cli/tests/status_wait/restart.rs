//! 032-1388: what a named wait does while no daemon serves the worktree. One that
//! comes or leaves holds its lock, and the wait stays for it. Else none is there.
use super::{Repo, unseen::tested};
use squeal_json::Value;
use std::{
    fs::File,
    thread::{scope, sleep},
    time::{Duration, Instant},
};

const WAIT: &[&str] = &["--wait=20000", "x.test.mjs"];
const SHORT: Duration = Duration::from_secs(5);

/// The lock of a daemon that does not listen.
fn lock(r: &Repo) -> File {
    let path = r.root.join(".git/squeal/daemon-lifetime.lock");
    let file = File::options().read(true).write(true).open(path).unwrap();
    file.try_lock().unwrap();
    file
}

fn unheld(r: &Repo) -> bool {
    let path = r.root.join(".git/squeal/daemon-lifetime.lock");
    File::open(path).unwrap().try_lock_shared().is_ok()
}

fn none(told: &Value) {
    assert_eq!(told["selection"]["reason"], "no-daemon", "{told}");
}

/// The last look can run out of time. The command took that for a sign of a
/// daemon and looked on, often until the end of the wait.
#[test]
fn a_long_wait_with_no_daemon_says_so_at_once() {
    let r = tested();
    for _ in 0..3 {
        let began = Instant::now();
        none(&r.status(WAIT, 3));
        assert!(began.elapsed() < SHORT, "{:?}", began.elapsed());
    }
}

/// It serves another worktree, and holds its lock for that.
#[test]
fn nor_does_it_wait_for_a_daemon_that_left_this_worktree() {
    let r = tested();
    let add = ["worktree", "add", "-q", "--detach", "../a"];
    assert!(r.cmd("git").args(add).status().unwrap().success());
    let mut daemon = r.start();
    let linked = r.home.join("a");
    let at = |args: &[&str]| {
        let mut command = r.cmd(env!("CARGO_BIN_EXE_squeal"));
        let done = command.current_dir(&linked).args(args).output().unwrap();
        (done.status.code(), String::from_utf8(done.stdout).unwrap())
    };
    for args in [&["start"][..], &["stop"]] {
        let (code, text) = at(args);
        assert_eq!(code, Some(0), "{args:?} {text}");
    }
    for _ in 0..3 {
        let began = Instant::now();
        let (code, text) = at(&["status", "--wait=20000", "x.test.mjs"]);
        assert_eq!(code, Some(3), "{text}");
        assert!(text.contains("no daemon"), "{text}");
        assert!(began.elapsed() < SHORT, "{:?}", began.elapsed());
    }
    r.stop();
    assert!(daemon.wait().unwrap().success());
}

/// On a busy computer a daemon can need long before it listens.
#[test]
fn a_wait_stays_for_a_daemon_that_has_begun() {
    let r = tested();
    let held = lock(&r);
    let mut daemon = scope(|s| {
        let wait = s.spawn(|| r.status(WAIT, 0));
        sleep(Duration::from_millis(2500));
        assert!(!wait.is_finished());
        drop(held);
        let daemon = r.start();
        let told = wait.join().unwrap();
        assert_eq!(told["selection"]["result"], "pass", "{told}");
        daemon
    });
    r.stop();
    assert!(daemon.wait().unwrap().success());
}

/// One daemon ends its work, and a command or a hook starts the next one.
#[test]
fn a_wait_that_begins_between_two_daemons_has_its_verdict() {
    let r = tested();
    for _ in 0..3 {
        let mut old = r.start();
        r.status(WAIT, 0);
        scope(|s| {
            r.stop();
            let wait = s.spawn(|| r.status(WAIT, 0));
            assert!(old.wait().unwrap().success());
            r.run(&["start"], 0);
            assert_eq!(wait.join().unwrap()["selection"]["result"], "pass");
        });
        r.stop();
        let end = Instant::now() + SHORT;
        while !unheld(&r) {
            assert!(Instant::now() < end);
            sleep(Duration::from_millis(20));
        }
    }
}

/// The old daemon is gone and nobody holds its lock, when a command starts the
/// next one, up to just before a wait with no daemon would end.
#[test]
fn a_wait_has_the_verdict_of_a_daemon_that_starts_after_it_began() {
    let r = tested();
    let mut without = Vec::new();
    for after in [600, 700, 725, 750, 775, 800, 900, 1000, 1100] {
        scope(|s| {
            let began = Instant::now();
            let wait = s.spawn(|| {
                let args = [&["status", "--json"][..], WAIT].concat();
                let mut command = r.cmd(env!("CARGO_BIN_EXE_squeal"));
                command.args(args).output().unwrap()
            });
            sleep(Duration::from_millis(after));
            assert!(unheld(&r), "{after}");
            let from = began.elapsed();
            r.run(&["start"], 0);
            let to = began.elapsed();
            let done = wait.join().unwrap();
            if done.status.code() != Some(0) {
                without.push((after, from, to, done.status.code()));
            }
        });
        r.stop();
        let end = Instant::now() + SHORT;
        while !unheld(&r) {
            assert!(Instant::now() < end);
            sleep(Duration::from_millis(20));
        }
    }
    assert!(without.is_empty(), "{without:?}");
}

/// A daemon with another `XDG_RUNTIME_DIR` holds the lock too, and never listens here.
#[test]
fn a_wait_does_not_stay_for_ever_for_a_daemon_that_never_listens() {
    let r = tested();
    let _held = lock(&r);
    let began = Instant::now();
    none(&r.status(WAIT, 3));
    let took = began.elapsed().as_secs();
    assert!((10..15).contains(&took), "{took}");
}
