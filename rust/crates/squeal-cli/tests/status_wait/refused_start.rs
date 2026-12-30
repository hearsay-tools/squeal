//! 032-1232: a daemon refuses one step of a session start, or its answer gets
//! lost. The start printed nothing then, with exit 0. It has a second try, and
//! when that fails too the session hears it.
use super::{
    Repo,
    relay::{Instead, Relay},
};
use squeal_daemon::socket::Refusal;
use squeal_json::{object, to_string};
use std::{io::Write, path::Path, process::Stdio};

const ONCE: [(&str, Instead); 5] = [
    ("busy", Instead::Refuse(Refusal::Busy)),
    ("unavailable", Instead::Refuse(Refusal::Unavailable)),
    ("failed", Instead::Refuse(Refusal::Failed)),
    ("conflict", Instead::Refuse(Refusal::Conflict)),
    ("lost", Instead::Lose),
];

/// What a session start prints, and why it printed nothing.
fn start(r: &Repo, relay: &Relay, at: &Path, session: &str) -> (String, String) {
    let payload = object! {
        "cwd"=>at.to_str().unwrap(), "session_id"=>session,
        "hook_event_name"=>"SessionStart", "source"=>"startup"
    };
    let mut child = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .env("XDG_RUNTIME_DIR", relay.runtime())
        .env("SQUEAL_HOOK_DEBUG", "1")
        .current_dir(at)
        .args(["hook", "claude-code", "session-start"])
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
                let line = format!(
                    "{session}: {} calls, step {:?}, said {:?}, {why:?}",
                    calls.len(),
                    calls.get(step).map(|c| (
                        c.tag,
                        c.body
                            .chars()
                            .rev()
                            .take(150)
                            .collect::<Vec<_>>()
                            .into_iter()
                            .rev()
                            .collect::<String>()
                    )),
                    text.chars().skip(70).take(90).collect::<String>()
                );
                println!("{line}");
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
    assert!(silent.is_empty(), "{} silent starts", silent.len());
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
