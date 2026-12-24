//! 032-139: real shell entries, stream handoff and durable consumer effects.
use super::*;
use command::Call;
use consumers::{Turn, TurnStamp};
use squeal_engine::outcomes::Outcome;
use squeal_hooks::Harness::Antigravity;
use squeal_json::{array, parse, to_string};
use std::{
    fs, io,
    time::{Duration, Instant},
};

const CURRENT: &str = "\nKnown failures: 1 ([app] x.test.mjs > linked); all 1 test file is current (run on the files as they are now).";
fn failure(punctuation: char) -> String {
    format!("SQUEAL · 1 check changed (1 test) at revision 1
Revision 1 (changed helper.mjs){punctuation} No dependencies are installed in this worktree; failures that cannot find a package are expected until an install.

FAIL  [app] x.test.mjs > linked
      PASS -> FAIL, seen by Squeal's run at revision 1
      fixed diagnostic
      at x.test.mjs:26:33
      its imports include files changed here since this session started: helper.mjs

Full output: squeal why '[app] x.test.mjs > linked'")
}

fn event(pair: &Pair<'_>, h: Harness, name: &str) -> Value {
    let cwd = pair.roots[0].name();
    if h == Antigravity {
        object! {
            "cwd" => cwd,
            "hookEventName" => name,
            "conversationId" => "session",
            "invocationNum" => 0
        }
    } else {
        object! {
            "cwd" => cwd,
            "hook_event_name" => name,
            "session_id" => "session"
        }
    }
}

fn prompt(pair: &Pair<'_>, h: Harness) -> Call {
    let (entry, name) = if h == Antigravity {
        ("pre-invocation", "PreInvocation")
    } else {
        ("user-prompt-submit", "UserPromptSubmit")
    };
    pair.native(0, h, entry, event(pair, h, name), Capture)
}

#[track_caller]
fn stdout(call: Call) -> String {
    let out = call.finish();
    assert_eq!((out.code, out.err), (0, String::new()));
    out.out.unwrap()
}

fn context_json(h: Harness, event: &str, text: &str) -> String {
    let envelope = if h == Antigravity {
        object! {"injectSteps"=>array![object! {"systemMessage"=>object! {"systemMessage"=>text}}]}
    } else {
        object! {"hookSpecificOutput"=>object! {"hookEventName"=>event,"additionalContext"=>text}}
    };
    to_string(&envelope)
}

fn paid(pair: &Pair<'_>, h: Harness, agent: &str, payload: Value) -> Pin {
    let out = stdout(pair.native(0, h, "session-start", payload, Capture));
    let json = parse(&out).unwrap();
    let text = if h == Antigravity {
        &json["injectSteps"][0]["systemMessage"]["systemMessage"]
    } else {
        &json["hookSpecificOutput"]["additionalContext"]
    };
    let text = text.as_str().unwrap();
    assert!(text.contains("SQUEAL"));
    let name = if agent == "main" {
        "SessionStart"
    } else {
        "SubagentStart"
    };
    assert_eq!(out, context_json(h, name, text));
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        let pin = pair.key(0, "session", agent).resolve(tx)?.unwrap();
        assert_eq!(pin.harness(tx)?, h);
        assert!(pin.read(tx, Slot::RegistrationOwed)?.stored().is_none());
        Ok(pin)
    })
    .unwrap()
}

fn register(pair: &Pair<'_>, h: Harness) -> Pin {
    let payload = if h == Antigravity {
        event(pair, h, "SessionStart")
    } else {
        start(pair, "startup")
    };
    let pin = paid(pair, h, "main", payload);
    assert_eq!(stdout(prompt(pair, h)), "");
    let initial = state(pair, &pin);
    assert!(initial.turn.idle.is_none() && !initial.told_failure);
    pin
}

#[derive(PartialEq)]
struct State {
    turn: Turn,
    stamp: TurnStamp,
    leaving: Option<i64>,
    seen: i64,
    delivered: Option<i64>,
    told_failure: bool,
    revision: i64,
    recorded: bool,
}

// The private waiter can briefly hold store.sqlite while we poll. Retry only
// plain SQLITE_BUSY, after snapshot has released its validated read transaction.
fn poll_snapshot<T>(budget: Duration, mut read: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let start = Instant::now();
    let mut attempts = 0;
    loop {
        attempts += 1;
        let result = read();
        let Err(ref error) = result else {
            return result;
        };
        let code = error
            .get_ref()
            .and_then(|e| e.downcast_ref::<rusqlite::Error>())
            .and_then(rusqlite::Error::sqlite_error);
        // 261: another process recovers the log at this moment.
        if !code.is_some_and(|e| {
            [
                rusqlite::ffi::SQLITE_BUSY,
                rusqlite::ffi::SQLITE_BUSY_RECOVERY,
            ]
            .contains(&e.extended_code.get())
        }) {
            return result;
        }
        let remaining = budget.saturating_sub(start.elapsed());
        if !remaining.is_zero() {
            std::thread::sleep(remaining.min(Duration::from_millis(2)));
        }
        if start.elapsed() >= budget {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                format!(
                    "store.sqlite state: SQLITE_BUSY (5), attempts={attempts} budget={budget:?}: {error}"
                ),
            ));
        }
    }
}

#[test]
fn state_poll_only_retries_plain_busy_and_reports_exhaustion() {
    use rusqlite::ffi;
    let failure =
        |code| io::Error::other(rusqlite::Error::SqliteFailure(ffi::Error::new(code), None));
    for code in [
        ffi::SQLITE_LOCKED,
        ffi::SQLITE_BUSY_RECOVERY,
        ffi::SQLITE_BUSY_SNAPSHOT,
    ] {
        let mut first = Some(failure(code));
        let error = poll_snapshot(Duration::from_secs(1), || {
            Err::<(), _>(first.take().expect("retried a non-busy error"))
        })
        .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Other);
    }
    let mut first = Some(failure(ffi::SQLITE_BUSY));
    poll_snapshot(Duration::from_secs(1), || first.take().map_or(Ok(()), Err)).unwrap();
    let error =
        poll_snapshot(Duration::ZERO, || Err::<(), _>(failure(ffi::SQLITE_BUSY))).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    assert!(error.to_string().contains("SQLITE_BUSY (5)"), "{error}");
}

fn state(pair: &Pair<'_>, pin: &Pin) -> State {
    let read = |tx: &rusqlite::Transaction<'_>| {
        let c = consumers::candidates(tx, &pin.key().identity().worktree_id)?
            .into_iter()
            .find(|c| c.pin == *pin)
            .expect("lost the original generation");
        Ok(State {
            turn: pin.turn(tx)?,
            stamp: pin.turn_stamp(tx)?,
            leaving: c.leaving_at,
            seen: c.last_seen_at,
            delivered: c.last_delivered_at,
            told_failure: pin
                .view(tx)?
                .stored()
                .values()
                .any(|e| e.outcome == Outcome::Fail),
            revision: pin
                .read(tx, Slot::Revision)?
                .stored()
                .unwrap()
                .as_i64()
                .unwrap(),
            recorded: pin.read(tx, Slot::StopWait)?.waits(pin.harness(tx)?),
        })
    };
    poll_snapshot(Duration::from_millis(250), || {
        writer::snapshot(pair.scratch, StoreKind::Main, read)
    })
    .unwrap()
}

fn delivered(pair: &Pair<'_>, pin: &Pin, before: &State) -> State {
    let after = state(pair, pin);
    assert!(after.told_failure && after.delivered.is_some() && after.delivered != before.delivered);
    assert_eq!(after.revision, 1);
    assert!(after.seen >= before.seen && after.turn.idle.is_none());
    after
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn codex_stop_lost_then_paid_once() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        let pin = register(pair, Codex);
        pair.roots[0].edit("broken", "fail");
        pair.produced(&d, 0, 1, 1);
        let before = state(pair, &pin);
        let stop = || event(pair, Codex, "Stop");
        lost_live(pair, 0, Codex, "stop", stop());
        assert!(state(pair, &pin) == before);
        let retry = || stdout(pair.native(0, Codex, "stop", stop(), Capture));
        assert_eq!(
            retry(),
            to_string(&object! {"decision"=>"block","reason"=>failure(':')+CURRENT})
        );
        delivered(pair, &pin, &before);
        for _ in 0..2 {
            assert_eq!(retry(), "");
            assert!(state(pair, &pin).turn.idle.is_some());
        }
        pair.shutdown(d);
    });
}

fn quiet(h: Harness, entry: &str, flag: &str) {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        let pin = register(pair, h);
        pair.roots[0].edit("broken", "quiet");
        pair.produced(&d, 0, 1, 1);
        let before = state(pair, &pin);
        let cwd = pair.roots[0].name();
        let payload = match flag {
            "active" => {
                object! {
                    "cwd" => cwd,
                    "session_id" => "session",
                    "hook_event_name" => "Stop",
                    "stop_hook_active" => true
                }
            }
            "cancelled" => {
                object! {
                    "cwd" => cwd,
                    "conversationId" => "session",
                    "hookEventName" => "Stop",
                    "terminationReason" => "USER_CANCELED"
                }
            }
            "busy" => {
                object! {
                    "cwd" => cwd,
                    "conversationId" => "session",
                    "hookEventName" => "Stop",
                    "fullyIdle" => false
                }
            }
            _ => event(pair, h, "Interrupt"),
        };
        assert_eq!(
            stdout(pair.native(0, h, entry, payload.clone(), Capture)),
            ""
        );
        let ended = state(pair, &pin);
        assert!(!ended.told_failure && ended.stamp == before.stamp);
        assert_eq!(ended.delivered, before.delivered);
        let idle = ended.turn.idle.as_ref().unwrap();
        assert_eq!(idle.revision, Some(1));
        assert!(idle.handoff_at.is_none());
        assert_eq!(idle.files, ["app\0x.test.mjs"]);
        if h == Antigravity {
            assert_eq!(stdout(pair.native(0, h, "stop-slow", payload, Capture)), "");
            assert!(state(pair, &pin) == ended);
        }
        assert_eq!(
            stdout(prompt(pair, h)),
            context_json(h, "UserPromptSubmit", &failure('.'))
        );
        delivered(pair, &pin, &ended);
        assert_eq!(stdout(prompt(pair, h)), "");
        pair.shutdown(d);
    });
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn codex_quiet_and_interrupt() {
    quiet(Codex, "stop", "active");
    quiet(Codex, "interrupt", "interrupt");
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn antigravity_guards() {
    quiet(Antigravity, "stop", "cancelled");
    quiet(Antigravity, "stop", "busy");
}

#[path = "endings/claude.rs"]
mod claude;
#[path = "endings/codex.rs"]
mod codex;
#[path = "endings/gate.rs"]
mod gate;
#[path = "endings/slow.rs"]
mod slow;
