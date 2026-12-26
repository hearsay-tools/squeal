//! 032-681: the daemon answers a few questions of a kind at a time and refuses
//! the next as Busy, unread. Commands that start together meet that. Each asks
//! again until its own limit, and at the limit says what it met.
use super::{
    Repo,
    relay::{CHECKPOINT, Call, Instead, REGISTER, REMOTE, Relay, STATS},
};
use squeal_daemon::socket::Refusal;
use std::{
    path::{Path, PathBuf},
    process::{Child, Output, Stdio},
    time::Duration,
};

const LINKED: [&str; 6] = ["../a", "../b", "../c", "../d", "../e", "../f"];

fn linked(r: &Repo) -> PathBuf {
    r.home.join("a")
}

const BUSY: Option<Instead> = Some(Instead::Refuse(Refusal::Busy));

/// A daemon that serves the main worktree, and linked ones it does not know.
fn served() -> (Repo, std::process::Child) {
    let r = Repo::new();
    let daemon = r.start();
    r.run(&["status", "--wait", "20000"], 0);
    for at in LINKED {
        let add = ["worktree", "add", "-q", "--detach", at];
        assert!(r.cmd("git").args(add).status().unwrap().success());
    }
    (r, daemon)
}

fn spawn(r: &Repo, relay: &Relay, at: &Path, args: &[&str]) -> Child {
    r.cmd(env!("CARGO_BIN_EXE_squeal"))
        .env("XDG_RUNTIME_DIR", relay.runtime())
        .current_dir(at)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

/// The exit code and all it said.
fn said(out: Output) -> (Option<i32>, String) {
    let text = [out.stdout, out.stderr].concat();
    (out.status.code(), String::from_utf8(text).unwrap())
}

pub(super) fn one(r: &Repo, relay: &Relay, at: &Path, args: &[&str]) -> (Option<i32>, String) {
    said(spawn(r, relay, at, args).wait_with_output().unwrap())
}

fn count(relay: &Relay, tag: u8) -> usize {
    relay.calls().iter().filter(|c| c.tag == tag).count()
}

/// All places for questions of this kind are taken for a while.
fn taken(r: &Repo, tag: u8, ms: u64) -> Relay {
    let until = Duration::from_millis(ms);
    Relay::replying(r, move |c, _| {
        (c.tag == tag && c.at < until).then_some(BUSY).flatten()
    })
}

fn tells_busy(text: &str) {
    assert!(text.contains("the daemon is busy"), "{text}");
    not_absent(text);
}

pub(super) fn not_absent(text: &str) {
    for wrong in ["no daemon", "No daemon", "starts one", "reached or started"] {
        assert!(!text.contains(wrong), "{wrong}: {text}");
    }
}

#[test]
fn six_starts_beside_taken_places_all_serve() {
    let (r, mut daemon) = served();
    let relay = taken(&r, STATS, 400);
    let six = LINKED.map(|at| spawn(&r, &relay, &r.home.join(&at[3..]), &["start"]));
    for start in six {
        let (code, text) = said(start.wait_with_output().unwrap());
        assert_eq!(code, Some(0), "{text}\n{}", relay.timeline());
    }
    r.stop();
    daemon.wait().unwrap();
}

/// Also the question that registers: a busy daemon did not take it.
#[test]
fn a_start_registers_once_the_daemon_is_free() {
    let (r, mut daemon) = served();
    let relay = Relay::replying(&r, |c, before| {
        let asked = before.iter().filter(|b| b.tag == c.tag).count();
        ([STATS, REGISTER].contains(&c.tag) && asked < 3)
            .then_some(BUSY)
            .flatten()
    });
    let (code, text) = one(&r, &relay, &linked(&r), &["start"]);
    assert_eq!(code, Some(0), "{text}\n{}", relay.timeline());
    assert_eq!(count(&relay, REGISTER), 4, "{}", relay.timeline());
    r.stop();
    daemon.wait().unwrap();
}

#[test]
fn a_start_says_at_its_limit_that_the_daemon_is_busy() {
    let (r, mut daemon) = served();
    // It serves the first already, and not the second.
    let relay = taken(&r, STATS, 600_000);
    let two = [&r.root, &linked(&r)].map(|at| spawn(&r, &relay, at, &["start"]));
    for start in two {
        let (code, text) = said(start.wait_with_output().unwrap());
        assert_eq!(code, Some(1), "{text}");
        tells_busy(&text);
        assert!(relay.elapsed() >= Duration::from_secs(30), "{text}");
    }
    r.stop();
    daemon.wait().unwrap();
}

/// The daemon took the question and its answer was lost: it is not sent again.
#[test]
fn a_registration_whose_answer_is_lost_is_sent_once() {
    for args in [&["start"][..], &["run", "--fast", "--wait", "20000"]] {
        let (r, mut daemon) = served();
        let relay = Relay::replying(&r, |c: &Call, _| {
            (c.tag == REGISTER).then_some(Instead::Lose)
        });
        let (code, text) = one(&r, &relay, &linked(&r), args);
        assert_eq!(code, Some(0), "{args:?} {text}\n{}", relay.timeline());
        assert_eq!(count(&relay, REGISTER), 1, "{}", relay.timeline());
        r.stop();
        daemon.wait().unwrap();
    }
}

const RUN: &[&str] = &["run", "--fast", "--wait", "20000"];

#[test]
fn status_and_run_answer_once_the_daemon_is_free() {
    let (r, mut daemon) = served();
    for (args, tag) in [
        (&["status"][..], STATS),
        (&["status"], CHECKPOINT),
        (RUN, STATS),
    ] {
        let relay = taken(&r, tag, 300);
        let (code, text) = one(&r, &relay, &r.root, args);
        assert_eq!(code, Some(0), "{args:?} {text}\n{}", relay.timeline());
        for wrong in ["busy", "no daemon", "No daemon", "may already"] {
            assert!(!text.contains(wrong), "{args:?} {wrong}: {text}");
        }
    }
    r.stop();
    daemon.wait().unwrap();
}

#[test]
fn status_and_run_say_at_their_limit_that_the_daemon_is_busy() {
    let (r, mut daemon) = served();
    for (args, tag, end) in [
        (&["status"][..], STATS, 0),
        (&["status", "--full"], STATS, 0),
        (&["status"], CHECKPOINT, 0),
        (&["run", "--fast"], STATS, 1),
        (&["run", "--fast", "--wait", "1500"], STATS, 3),
        (&["run", "--fast", "--wait", "1500"], REMOTE, 3),
    ] {
        let relay = taken(&r, tag, 600_000);
        let (code, text) = one(&r, &relay, &r.root, args);
        assert_eq!(code, Some(end), "{args:?} {text}\n{}", relay.timeline());
        tells_busy(&text);
    }
    r.stop();
    daemon.wait().unwrap();
}

/// A busy daemon says nothing about a worktree that was stopped.
#[test]
fn a_stopped_worktree_stays_stopped_beside_a_busy_daemon() {
    let (r, mut daemon) = served();
    let linked = linked(&r);
    let direct = taken(&r, STATS, 0);
    for args in [&["start"][..], &["status", "--wait", "20000"], &["stop"]] {
        let (code, text) = one(&r, &direct, &linked, args);
        assert_eq!(code, Some(0), "{args:?} {text}");
    }
    let relay = taken(&r, STATS, 600_000);
    let (_, text) = one(&r, &relay, &linked, &["status"]);
    assert!(text.contains("stopped by request"), "{text}");
    r.stop();
    daemon.wait().unwrap();
}
