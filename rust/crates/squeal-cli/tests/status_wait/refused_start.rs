//! 032-1232: a daemon refuses one step of a session start, or its answer gets
//! lost. The start printed nothing then, with exit 0. It has a second try, and
//! when that fails too the session hears it.
mod crossed;
use super::{
    Repo,
    relay::{Instead, Relay},
};
use squeal_daemon::socket::Refusal;
use squeal_json::{object, to_string};
use std::{
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
    sync::Mutex,
    time::Duration,
};

const ONCE: [(&str, Instead); 5] = [
    ("busy", Instead::Refuse(Refusal::Busy)),
    ("unavailable", Instead::Refuse(Refusal::Unavailable)),
    ("failed", Instead::Refuse(Refusal::Failed)),
    ("conflict", Instead::Refuse(Refusal::Conflict)),
    ("lost", Instead::Lose),
];

/// `squeal_daemon::socket::message`: the lifecycle's checked Open.
const OPEN: u8 = 11;

fn hook(r: &Repo, at: &Path, name: &str) -> Command {
    let mut hook = r.cmd(env!("CARGO_BIN_EXE_squeal"));
    hook.env("SQUEAL_HOOK_DEBUG", "1")
        .current_dir(at)
        .args(["hook", "claude-code", name]);
    hook
}

fn sent(hook: Command, at: &Path, session: &str, event: &str) -> Output {
    sent_from(hook, at, session, event, "startup")
}

fn sent_from(mut hook: Command, at: &Path, session: &str, event: &str, source: &str) -> Output {
    let payload = object! {
        "cwd"=>at.to_str().unwrap(),
        "session_id"=>session,
        "hook_event_name"=>event, "source"=>source, "prompt"=>"go on",
        "tool_calls"=>squeal_json::array![]
    };
    let mut child = hook
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    input.write_all(to_string(&payload).as_bytes()).unwrap();
    drop(input);
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "{out:?}");
    out
}

/// What a session start prints, and why it printed nothing.
fn start(r: &Repo, relay: &Relay, at: &Path, session: &str) -> (String, String) {
    let mut start = hook(r, at, "session-start");
    start.env("XDG_RUNTIME_DIR", relay.runtime());
    let out = sent(start, at, session, "SessionStart");
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (text(out.stdout), text(out.stderr))
}

/// Whatever step it is, in a worktree that has an engine or gets one.
#[test]
fn a_session_start_refused_once_still_reports() {
    let r = Repo::new();
    let mut daemon = r.start();
    r.run(&["status", "--wait", "20000"], 0);
    let mut silent = vec![];
    for fresh in [false, true] {
        for (name, instead) in ONCE {
            for step in 0.. {
                let session = format!("{fresh}-{name}-{step}");
                let mut at = r.root.clone();
                if fresh {
                    at = r.home.join(&session);
                    let add = ["worktree", "add", "-q", "--detach"];
                    assert!(r.cmd("git").args(add).arg(&at).status().unwrap().success());
                }
                let relay = Relay::replying(&r, move |_, before| {
                    (before.len() == step).then_some(instead)
                });
                let (text, why) = start(&r, &relay, &at, &session);
                let calls = relay.calls();
                assert_eq!(relay.failure(), None, "{session}");
                let tag = calls.get(step).map(|call| call.tag);
                let line = format!("{session}, question {tag:?}: {why:?}");
                if fresh {
                    let mut stop = r.cmd(env!("CARGO_BIN_EXE_squeal"));
                    stop.current_dir(&at).arg("stop").output().unwrap();
                }
                if text.is_empty() {
                    silent.push(line);
                }
                if calls.len() <= step {
                    break;
                }
            }
        }
    }
    r.stop();
    daemon.wait().unwrap();
    assert!(silent.is_empty(), "silent starts: {silent:#?}");
}

/// Every try ends the same way.
#[test]
fn a_session_start_that_is_always_refused_says_so() {
    let r = Repo::new();
    let mut daemon = r.start();
    r.run(&["status", "--wait", "20000"], 0);
    for (name, instead) in ONCE {
        let relay = Relay::replying(&r, move |call, _| {
            call.body.contains(r#"["preflight""#).then_some(instead)
        });
        let (text, why) = start(&r, &relay, &r.root, name);
        assert!(
            text.contains("SQUEAL · No results at this start"),
            "{name}: {text:?} {why:?} {}",
            relay.timeline()
        );
        assert!(text.contains("status` shows the results now"), "{text}");
    }
    r.stop();
    daemon.wait().unwrap();
}

/// A daemon under load also refuses late. A start that asked again and again
/// met its deadline, which ends it without a word.
#[test]
fn a_session_start_that_is_refused_late_says_so() {
    let r = Repo::new();
    let mut daemon = r.start();
    r.run(&["status", "--wait", "20000"], 0);
    for late in [400, 650, 900, 1200] {
        for (name, instead) in ONCE {
            let relay = Relay::replying(&r, move |call, _| {
                let asked = call.body.contains(r#"["preflight""#);
                asked.then(|| {
                    std::thread::sleep(Duration::from_millis(late));
                    instead
                })
            });
            let (text, why) = start(&r, &relay, &r.root, &format!("{name}-{late}"));
            assert!(
                text.contains("SQUEAL · No results at this start"),
                "{name}, {late} ms: {text:?} {why:?} {}",
                relay.timeline()
            );
        }
    }
    r.stop();
    daemon.wait().unwrap();
}

/// Its end, or a newer start of the same session, right after its own Open. The
/// daemon refuses its next step, and a second Open would bring it back.
#[test]
fn a_session_start_that_was_overtaken_does_not_open_again() {
    let r = Repo::new();
    let mut daemon = r.start();
    r.run(&["status", "--wait", "20000"], 0);
    for (name, event) in [
        ("session-end", "SessionEnd"),
        ("session-start", "SessionStart"),
    ] {
        let next = Mutex::new(Some(hook(&r, &r.root, name)));
        let root = r.root.clone();
        let relay = Relay::replying(&r, move |_, before| {
            if before.last()?.tag == OPEN
                && let Some(next) = next.lock().unwrap().take()
            {
                let out = sent(next, &root, name, event);
                assert!(out.stderr.is_empty(), "{out:?}");
            }
            None
        });
        let (text, why) = start(&r, &relay, &r.root, name);
        let opens = relay.calls().iter().filter(|c| c.tag == OPEN).count();
        assert_eq!(opens, 1, "{name}: {}", relay.timeline());
        assert_eq!(relay.failure(), None, "{name}");
        assert_eq!(text, "", "{name}");
        assert!(why.contains("the session ended meanwhile"), "{name}: {why}");
    }
    r.stop();
    daemon.wait().unwrap();
}

/// The daemon may have registered the session, which can end before a second
/// Open. That one would bring it back for good.
#[test]
fn a_session_start_whose_open_may_have_worked_does_not_open_again() {
    let r = Repo::new();
    let mut daemon = r.start();
    r.run(&["status", "--wait", "20000"], 0);
    for (name, instead) in ONCE {
        if matches!(name, "busy" | "conflict") {
            continue;
        }
        let end = Mutex::new(Some(hook(&r, &r.root, "session-end")));
        let root = r.root.clone();
        let relay = Relay::replying(&r, move |call, before| {
            if before.last().is_some_and(|c| c.tag == OPEN)
                && let Some(end) = end.lock().unwrap().take()
            {
                sent(end, &root, name, "SessionEnd");
            }
            let first = before.iter().all(|c| c.tag != OPEN);
            (call.tag == OPEN && first).then_some(instead)
        });
        let (text, why) = start(&r, &relay, &r.root, name);
        let opens = relay.calls().iter().filter(|c| c.tag == OPEN).count();
        assert_eq!(opens, 1, "{name}: {}", relay.timeline());
        assert_eq!(relay.failure(), None, "{name}");
        assert!(
            text.contains("No results at this start") && text.contains("Your next tool call"),
            "{name}: {text:?} {why:?}"
        );
    }
    r.stop();
    daemon.wait().unwrap();
}
