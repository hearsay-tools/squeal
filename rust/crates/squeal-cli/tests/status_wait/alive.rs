//! 032-1022 (issue #277): a named status that got no answer in its 750 ms told a
//! daemon that serves this worktree as down, where a plain status says alive.
use super::{
    Repo,
    busy::{not_absent, one},
    relay::{CHECKPOINT, Instead, REFRESH, Relay, STATS},
};
use squeal_daemon::{
    scratch::Scratch,
    socket::{self, Refusal, Request},
};
use squeal_json::{Value, parse};
use std::{
    path::Path,
    thread,
    time::{Duration, Instant},
};

const PLAIN: &[&str] = &["status"];
const NAMED: &[&str] = &["status", "x.test.mjs"];
const WAIT: &[&str] = &["status", "--wait", "1500", "x.test.mjs"];

/// The worktree's only test has passed, and its daemon runs.
fn passed() -> (Repo, std::process::Child) {
    let r = Repo::new();
    let daemon = r.start();
    r.status(&["--wait", "20000", "x.test.mjs"], 0);
    (r, daemon)
}

fn json(r: &Repo, relay: &Relay, at: &Path, args: &[&str]) -> (Option<i32>, Value) {
    let out = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .env("XDG_RUNTIME_DIR", relay.runtime())
        .current_dir(at)
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    (out.status.code(), parse(&text).unwrap())
}

/// A worktree with a daemon that has no time for it. No answer is no verdict.
fn alive_without_a_verdict(r: &Repo, relay: impl Fn() -> Relay) {
    for args in [PLAIN, NAMED, WAIT] {
        let relay = relay();
        let (code, told) = json(r, &relay, &r.root, args);
        let why = format!("{args:?} {}\n{}", told["daemon"], relay.timeline());
        assert_eq!(told["daemon"]["state"], "alive", "{why}");
        let named = args != PLAIN;
        assert_eq!(code, Some(if named { 3 } else { 0 }), "{why}");
        if named {
            assert_eq!(told["selection"]["reason"], "unsynced", "{why}");
            assert_eq!(told["selection"]["result"], "none", "{why}");
        }
        let (code, text) = one(r, &relay, &r.root, args);
        assert_eq!(code, Some(if named { 3 } else { 0 }), "{text}");
        not_absent(&text);
    }
}

#[test]
fn a_daemon_that_needs_longer_than_the_question_is_alive() {
    let (r, mut daemon) = passed();
    alive_without_a_verdict(&r, || {
        Relay::new(&r, |seen| {
            if [REFRESH, CHECKPOINT].contains(&seen.tag) {
                thread::sleep(Duration::from_secs(2));
            }
            false
        })
    });
    r.stop();
    daemon.wait().unwrap();
}

#[test]
fn a_daemon_that_refuses_as_busy_is_alive() {
    let (r, mut daemon) = passed();
    for tags in [&[STATS][..], &[REFRESH, CHECKPOINT], &[CHECKPOINT]] {
        alive_without_a_verdict(&r, || {
            Relay::replying(&r, |c, _| {
                tags.contains(&c.tag)
                    .then_some(Instead::Refuse(Refusal::Busy))
            })
        });
    }
    r.stop();
    daemon.wait().unwrap();
}

/// Down in both forms, with the reason that says so.
fn down(r: &Repo, relay: &Relay, at: &Path, stopped: bool) {
    for args in [PLAIN, NAMED, WAIT] {
        let (code, told) = json(r, relay, at, args);
        let why = format!("{args:?} {}\n{}", told["daemon"], relay.timeline());
        assert_eq!(told["daemon"]["state"], "down", "{why}");
        let named = args != PLAIN;
        assert_eq!(code, Some(if named { 3 } else { 0 }), "{why}");
        if named {
            assert_eq!(told["selection"]["reason"], "no-daemon", "{why}");
        }
        let (_, text) = one(r, relay, at, args);
        if stopped && !named {
            assert!(text.contains("stopped by request"), "{text}");
        }
        if named {
            assert!(text.contains("no daemon"), "{text}");
        }
    }
}

#[test]
fn a_stopped_worktree_is_down_also_beside_a_busy_daemon() {
    let (r, mut daemon) = passed();
    let linked = r.home.join("a");
    let add = ["worktree", "add", "-q", "--detach", "../a"];
    assert!(r.cmd("git").args(add).status().unwrap().success());
    let direct = Relay::new(&r, |_| false);
    for args in [&["start"][..], &["status", "--wait", "20000"], &["stop"]] {
        let (code, text) = one(&r, &direct, &linked, args);
        assert_eq!(code, Some(0), "{args:?} {text}");
    }
    down(&r, &direct, &linked, true);
    let busy = Relay::replying(&r, |c, _| {
        (c.tag == STATS).then_some(Instead::Refuse(Refusal::Busy))
    });
    down(&r, &busy, &linked, true);
    r.stop();
    daemon.wait().unwrap();
}

#[test]
fn a_daemon_that_is_gone_is_down() {
    let (r, mut daemon) = passed();
    let relay = Relay::new(&r, |_| false);
    r.stop();
    daemon.wait().unwrap();
    down(&r, &relay, &r.root, false);
}

/// It served this worktree when the command asked, and does not any more.
#[test]
fn a_daemon_that_ends_during_the_question_is_down() {
    for args in [NAMED, WAIT] {
        let (r, mut daemon) = passed();
        let (root, home) = (r.root.clone(), r.home.clone());
        let relay = Relay::replying(&r, move |c, _| {
            if c.tag != REFRESH {
                return None;
            }
            let end = Instant::now() + Duration::from_secs(10);
            let at = Scratch::open_live_in(&root, Some(home.clone())).unwrap();
            if let Ok(owner) = socket::ping(&at, end) {
                let _ = socket::call(&at, &owner, &Request::Shutdown, end);
            }
            Some(Instead::Lose)
        });
        let (code, told) = json(&r, &relay, &r.root, args);
        let why = format!("{args:?} {}\n{}", told["daemon"], relay.timeline());
        assert_eq!(told["daemon"]["state"], "down", "{why}");
        assert_eq!(code, Some(3), "{why}");
        daemon.wait().unwrap();
    }
}
