//! 032-1022 (issue #277): a named status that got no answer in its 750 ms told a
//! daemon that serves this worktree as down, where a plain status says alive.
use super::{
    Repo,
    busy::not_absent,
    relay::{CHECKPOINT, Instead, REFRESH, Relay, STATS, STATUS},
};
use squeal_daemon::{
    scratch::Scratch,
    socket::{self, Refusal, Request},
};
use squeal_json::{Value, parse};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, OnceLock},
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

/// `runtime`: where the command looks for the daemon's socket.
fn said(r: &Repo, runtime: &Path, at: &Path, args: &[&str]) -> (Option<i32>, String) {
    let out = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .env("XDG_RUNTIME_DIR", runtime)
        .current_dir(at)
        .args(args)
        .output()
        .unwrap();
    let text = [out.stdout, out.stderr].concat();
    (out.status.code(), String::from_utf8(text).unwrap())
}

fn json(r: &Repo, runtime: &Path, at: &Path, args: &[&str]) -> (Option<i32>, Value) {
    let (code, text) = said(r, runtime, at, &[args, &["--json"]].concat());
    // What the command says beside it comes after.
    let end = text.find("\n}\n").unwrap() + 2;
    (code, parse(&text[..end]).unwrap())
}

/// A worktree with a daemon that has no time for it. No answer is no verdict.
fn alive_without_a_verdict(r: &Repo, what: &str, relay: impl Fn() -> Relay) {
    for args in [PLAIN, NAMED, WAIT] {
        let relay = relay();
        let (code, told) = json(r, &relay.runtime(), &r.root, args);
        let why = format!("{args:?} {}\n{}", told["daemon"], relay.timeline());
        assert_eq!(told["daemon"]["state"], "alive", "{why}");
        let named = args != PLAIN;
        assert_eq!(code, Some(if named { 3 } else { 0 }), "{why}");
        if named {
            assert_eq!(told["selection"]["reason"], "unsynced", "{why}");
            assert_eq!(told["selection"]["result"], "none", "{why}");
            let waits = &told["selection"]["waitsFor"];
            assert_eq!(waits["what"], what, "{why}");
        }
        let (code, text) = said(r, &relay.runtime(), &r.root, args);
        assert_eq!(code, Some(if named { 3 } else { 0 }), "{text}");
        not_absent(&text);
    }
}

#[test]
fn a_daemon_that_needs_longer_than_the_question_is_alive() {
    let (r, mut daemon) = passed();
    alive_without_a_verdict(&r, "listing", || {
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
    for (tags, what) in [
        (&[STATS][..], "listing"),
        (&[REFRESH, CHECKPOINT], "listing"),
        (&[CHECKPOINT], "results"),
    ] {
        alive_without_a_verdict(&r, what, || {
            Relay::replying(&r, |c, _| {
                // Nor for the question that ends a look without the whole list.
                (tags.contains(&c.tag) || c.own()).then_some(Instead::Refuse(Refusal::Busy))
            })
        });
    }
    r.stop();
    daemon.wait().unwrap();
}

/// Down in both forms, with the reason that says so.
fn down(r: &Repo, runtime: &Path, at: &Path, stopped: bool) {
    for args in [PLAIN, NAMED, WAIT] {
        let (code, told) = json(r, runtime, at, args);
        let why = format!("{args:?} {told:?}");
        assert_eq!(told["daemon"]["state"], "down", "{why}");
        let named = args != PLAIN;
        assert_eq!(code, Some(if named { 3 } else { 0 }), "{why}");
        if named {
            assert_eq!(told["selection"]["reason"], "no-daemon", "{why}");
        }
        let (_, text) = said(r, runtime, at, args);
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
    for args in [&["start"][..], &["status", "--wait", "20000"], &["stop"]] {
        let (code, text) = said(&r, &r.home, &linked, args);
        assert_eq!(code, Some(0), "{args:?} {text}");
    }
    down(&r, &r.home, &linked, true);
    let busy = Relay::replying(&r, |c, _| {
        (c.tag == STATS).then_some(Instead::Refuse(Refusal::Busy))
    });
    down(&r, &busy.runtime(), &linked, true);
    r.stop();
    daemon.wait().unwrap();
}

#[test]
fn a_daemon_that_is_gone_is_down() {
    let (r, mut daemon) = passed();
    r.stop();
    daemon.wait().unwrap();
    down(&r, &r.home, &r.root, false);
}

/// It served this worktree when the command asked, and does not any more.
#[test]
fn a_daemon_that_ends_during_the_question_is_down() {
    for args in [NAMED, WAIT] {
        let (r, mut daemon) = passed();
        let (root, home) = (r.root.clone(), r.home.clone());
        // Its socket goes with it, so the one in front of it goes too.
        let front = Arc::new(OnceLock::<PathBuf>::new());
        let gone = front.clone();
        let relay = Relay::replying(&r, move |c, _| {
            if c.tag != REFRESH {
                return None;
            }
            fs::remove_dir_all(gone.wait()).unwrap();
            let end = Instant::now() + Duration::from_secs(10);
            let at = Scratch::open_live_in(&root, Some(home.clone())).unwrap();
            if let Ok(owner) = socket::ping(&at, end) {
                let _ = socket::call(&at, &owner, &Request::Shutdown, end);
            }
            Some(Instead::Lose)
        });
        front.set(relay.runtime().join("squeal")).unwrap();
        let (code, told) = json(&r, &relay.runtime(), &r.root, args);
        let why = format!("{args:?} {}\n{}", told["daemon"], relay.timeline());
        assert_eq!(told["daemon"]["state"], "down", "{why}");
        assert_eq!(code, Some(3), "{why}");
        daemon.wait().unwrap();
    }
}

/// It cannot answer anything, and it can go on at any moment.
#[test]
fn a_frozen_daemon_is_alive() {
    let (r, mut daemon) = passed();
    let signal = |name: &str| {
        let pid = daemon.id().to_string();
        assert!(r.cmd("kill").args([name, &pid]).status().unwrap().success());
    };
    signal("-STOP");
    let told = [PLAIN, NAMED, WAIT].map(|args| json(&r, &r.home, &r.root, args));
    signal("-CONT");
    for (code, told) in told {
        assert_eq!(told["daemon"]["state"], "alive", "{code:?} {told:?}");
        assert_ne!(told["selection"]["result"], "pass", "{told:?}");
    }
    r.stop();
    daemon.wait().unwrap();
}

/// The real program, eight at a time, and no relay. The daemon closes a
/// connection at the limit, which is no sign that it ends.
#[test]
fn many_commands_at_once_all_find_the_daemon_alive() {
    let r = Repo::new();
    for n in 0..300 {
        let test = "import test from 'node:test'; test('pass',()=>{});";
        fs::write(r.root.join(format!("{n}.test.mjs")), test).unwrap();
    }
    let mut daemon = r.start();
    r.status(&["--wait", "20000", "x.test.mjs"], 0);
    let forms: [&[&str]; 4] = [
        &["status", "--wait", "100", "--json"],
        &["status", "--wait", "100", "--json", "x.test.mjs"],
        &["status", "--json"],
        &["status", "--json", "x.test.mjs"],
    ];
    for _ in 0..10 {
        let all = [0, 0, 0, 0, 1, 1, 2, 3].map(|form| {
            let mut cmd = r.cmd(env!("CARGO_BIN_EXE_squeal"));
            cmd.args(forms[form]).stdout(Stdio::piped());
            (form, cmd.stderr(Stdio::null()).spawn().unwrap())
        });
        for (form, call) in all {
            let out = String::from_utf8(call.wait_with_output().unwrap().stdout).unwrap();
            let told = parse(&out).unwrap();
            let why = format!("{:?} {}", forms[form], told["daemon"]);
            assert_eq!(told["daemon"]["state"], "alive", "{why}");
            let reason = &told["selection"]["reason"];
            assert_ne!(*reason, "no-daemon", "{why}");
        }
    }
    r.stop();
    daemon.wait().unwrap();
}

const READS: [&[&str]; 3] = [PLAIN, &["why", "pass"], &["failures"]];
const PENDING: &str = "No verdict: the daemon has not stored its pass over the latest edits";

/// 032-1273: the daemon answers four questions of this kind at a time and
/// refuses the next one unread. That is no word of the edits.
#[test]
fn a_read_that_the_daemon_refuses_to_answer_calls_nothing_current() {
    let (r, mut daemon) = passed();
    for args in READS {
        // It has no time at all, or only not for the first questions.
        for refusals in [usize::MAX, 3] {
            let relay = Relay::replying(&r, move |c, before| {
                let asked = before.iter().filter(|c| c.tag == STATUS).count();
                (c.tag == STATUS && asked < refusals).then_some(Instead::Refuse(Refusal::Busy))
            });
            let start = Instant::now();
            let (code, text) = said(&r, &relay.runtime(), &r.root, args);
            let took = start.elapsed();
            println!("{args:?} refused {refusals}: {took:?}");
            let why = format!("{args:?} {refusals} {took:?} {text}\n{}", relay.timeline());
            assert_eq!(code, Some(0), "{why}");
            assert_eq!(text.contains(PENDING), refusals > 3, "{why}");
            assert!(refusals == 3 || !text.contains(", current"), "{why}");
            // It gives up after 750 ms. A plain status asks for more than this.
            assert!(args == PLAIN || took < Duration::from_millis(1500), "{why}");
        }
    }
    r.stop();
    daemon.wait().unwrap();
}

/// The daemon closes a question at its limit, a moment before the command gives
/// it up. That is no sign that the daemon ended.
#[test]
fn a_read_whose_question_runs_out_of_time_calls_nothing_current() {
    let (r, mut daemon) = passed();
    for args in [READS, READS].concat() {
        let relay = Relay::replying(&r, |c, _| {
            if c.tag != STATUS {
                return None;
            }
            let rest = c.rest().unwrap();
            std::thread::sleep(rest.saturating_sub(Duration::from_millis(2)));
            Some(Instead::Lose)
        });
        let (code, text) = said(&r, &relay.runtime(), &r.root, args);
        let why = format!("{args:?} {text}\n{}", relay.timeline());
        assert_eq!(code, Some(0), "{why}");
        assert!(
            text.contains(PENDING) && !text.contains(", current"),
            "{why}"
        );
    }
    r.stop();
    daemon.wait().unwrap();
}

/// Nor is silence, while somebody listens there.
#[test]
fn a_read_beside_a_frozen_daemon_calls_nothing_current() {
    let (r, mut daemon) = passed();
    let signal = |name: &str| {
        let pid = daemon.id().to_string();
        assert!(r.cmd("kill").args([name, &pid]).status().unwrap().success());
    };
    signal("-STOP");
    let told = READS.map(|args| {
        let start = Instant::now();
        let (code, text) = said(&r, &r.home, &r.root, args);
        println!("{args:?} frozen: {:?}", start.elapsed());
        (code, text)
    });
    signal("-CONT");
    for (code, text) in told {
        assert_eq!(code, Some(0), "{text}");
        assert!(
            text.contains(PENDING) && !text.contains(", current"),
            "{text}"
        );
    }
    r.stop();
    daemon.wait().unwrap();
    // Nobody is there: the results are as of the last look, and it says so.
    let (code, text) = said(&r, &r.home, &r.root, PLAIN);
    assert!(code == Some(0) && !text.contains(PENDING), "{text}");
}
