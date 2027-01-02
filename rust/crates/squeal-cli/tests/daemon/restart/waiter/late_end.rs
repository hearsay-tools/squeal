//! 032-510: the fast Stop hook loses its 1.8 s, its answer or its request.
//! The shipping waiter of the same Stop then records the end of the turn, so
//! a later failure still wakes the idle session, once. The daemon is frozen
//! between store writes, or a relay in front of its socket spoils one call.
use super::super::handover::{
    killed::{daemon, kill},
    start,
};
use super::resumed::{Idle, LONG, alive, end_turn, finish};
use super::*;

mod barrier;
pub(super) mod relay;
use relay::{Fault, through};

const NEWS: &str = "intentional";
/// Past the fast Stop's own 2 s, when a wrong late end would have landed.
const LATE: Duration = Duration::from_secs(4);

/// The daemon stopped outside a store write, until dropped.
struct Frozen(String);

impl Frozen {
    fn new(repo: &Repo) -> Self {
        let frozen = Self(daemon(repo).to_string());
        let store = db(repo);
        store.busy_timeout(Duration::ZERO).unwrap();
        until("a free store", repo, || {
            frozen.signal("-STOP");
            let free = store.execute_batch("BEGIN IMMEDIATE; ROLLBACK;").is_ok();
            if !free {
                frozen.signal("-CONT");
            }
            free
        });
        frozen
    }

    fn signal(&self, name: &str) {
        let _ = Command::new("kill").args([name, &self.0]).status();
    }
}

impl Drop for Frozen {
    fn drop(&mut self) {
        self.signal("-CONT");
    }
}

/// A turn still open over a gated test, and the waiter of its coming Stop.
pub(super) fn open() -> Idle {
    let (repo, layout, key) = session();
    let (listener, gate, _) = gated(&repo, &key);
    let waiter = Waiter::parked_for(&repo, "Stop", LONG);
    Idle {
        repo,
        layout,
        key,
        listener,
        gate: Some(gate),
        waiter,
    }
}

impl Idle {
    fn ended(&self) -> bool {
        turn(&self.repo, &self.key).1.idle.is_some()
    }

    /// The fast Stop beside a frozen daemon: silent, and no end recorded.
    fn cut_off(&self) -> Frozen {
        let frozen = Frozen::new(&self.repo);
        end_turn(&self.repo);
        assert!(!self.ended());
        frozen
    }

    fn ends_late(&self) {
        until("the late end", &self.repo, || self.ended());
    }

    fn stays_open(&mut self) {
        let by = Instant::now() + LATE;
        while Instant::now() < by {
            assert!(!self.ended(), "a working session was marked idle");
            thread::sleep(Duration::from_millis(50));
        }
    }

    fn fails(&mut self) {
        self.gate = None;
        until("the failure", &self.repo, || {
            results(&self.repo, "x.test.mjs")
                .iter()
                .any(|r| r.2 == "fail")
        });
    }

    fn wakes(&mut self) {
        self.gate = None;
        woke(self.woken());
        self.told_no_more();
    }
}

#[test]
fn a_stop_cut_off_by_a_frozen_daemon_still_wakes_once() {
    // Answered too late, or not at all long after the host gave up.
    for (hold, slow) in [(0, false), (0, true), (3, false)] {
        let mut s = open();
        let before = turn(&s.repo, &s.key).0;
        let slow = slow.then(|| {
            let extra = object! {"stop_hook_active" => false};
            Waiter::hook(&s.repo, "stop-slow", "Stop", LONG, extra)
        });
        let frozen = s.cut_off();
        thread::sleep(Duration::from_secs(hold));
        drop(frozen);
        s.ends_late();
        assert!(turn(&s.repo, &s.key).0 == before);
        s.wakes();
        if let Some(mut slow) = slow {
            quiet(finish(&mut slow));
        }
    }
}

#[test]
fn a_refused_stop_still_wakes_once() {
    let mut s = open();
    quiet(through(&s.repo, &s.layout, Fault::Refuse));
    assert!(!s.ended());
    s.ends_late();
    s.wakes();
}

#[test]
fn a_lost_reply_still_wakes_once() {
    // The end itself was committed: the waiter must leave it alone.
    let mut s = open();
    quiet(through(&s.repo, &s.layout, Fault::Lose));
    let before = turn(&s.repo, &s.key);
    assert!(before.1.idle.is_some());
    thread::sleep(LATE);
    assert!(turn(&s.repo, &s.key) == before);
    s.wakes();

    // The lost reply held the news and "keep going". Claude stopped instead.
    let mut s = open();
    s.fails();
    quiet(through(&s.repo, &s.layout, Fault::Lose));
    assert!(!s.ended());
    s.wakes();
}

/// 032-1059: a failure that was recorded before the Stop, which had no time for
/// it. An agent that hears it from nobody leaves its work broken.
#[test]
fn a_failure_from_before_a_stop_cut_off_still_wakes_once() {
    let mut s = open();
    s.fails();
    drop(s.cut_off());
    s.wakes();
}

#[test]
fn a_new_prompt_or_tool_call_before_the_late_end_keeps_the_session_working() {
    for (name, event) in [
        ("user-prompt-submit", "UserPromptSubmit"),
        ("post-tool-batch", "PostToolBatch"),
    ] {
        // Seen by the daemon, or itself cut off.
        for seen in [true, false] {
            let mut s = open();
            let frozen = s.cut_off();
            s.waiter.pause(&s.repo);
            let frozen = (!seen).then_some(frozen);
            let extra = object! {"tool_calls" => vec![object! {"tool_name" => "Edit"}]};
            claude(&s.repo, name, event, extra);
            drop(frozen);
            s.waiter.signal("-CONT");
            s.stays_open();
            s.fails();
            s.stays_open();
            // The news goes to the running turn, not to the old waiter.
            until("news in the turn", &s.repo, || {
                text(&batch(&s.repo)).contains(NEWS)
            });
            if !alive(&mut s.waiter) {
                quiet(finish(&mut s.waiter));
            }
        }
    }
}

#[test]
fn a_stop_told_to_keep_going_is_not_an_end() {
    let mut s = open();
    s.fails();
    let told = claude(
        &s.repo,
        "stop",
        "Stop",
        object! {"stop_hook_active" => false},
    );
    assert!(text(&told).contains(NEWS), "{told:?}");
    s.stays_open();
    assert!(alive(&mut s.waiter));
}

/// The prompt's waiter still holds the lock, so this Stop's is not needed.
#[test]
fn a_waiter_that_is_not_needed_still_records_the_end() {
    let (repo, layout, key) = session();
    let (listener, gate, _) = gated(&repo, &key);
    let mut s = Idle {
        waiter: Waiter::parked_for(&repo, "UserPromptSubmit", LONG),
        repo,
        layout,
        key,
        listener,
        gate: Some(gate),
    };
    let mut spare = Waiter::start(&s.repo, "Stop", LONG);
    drop(s.cut_off());
    quiet(finish(&mut spare));
    assert!(s.ended());
    s.wakes();
}

#[test]
fn the_daemon_restarts_between_the_cut_off_stop_and_the_failure() {
    for killed in [false, true] {
        let mut s = open();
        let frozen = s.cut_off();
        s.waiter.pause(&s.repo);
        if killed {
            kill(&s.repo);
            drop(frozen);
        } else {
            drop(frozen);
            stop(&s.repo, &[]);
        }
        start(&s.repo);
        s.waiter.signal("-CONT");
        s.ends_late();
        s.wakes_once();
    }
}

#[test]
fn another_session_in_the_worktree_keeps_its_own_turn_and_news() {
    let as_other = |event: &str| {
        let calls = vec![object! {"tool_name" => "Edit"}];
        object! {"session_id" => "other", "tool_calls" => calls, "hook_event_name" => event}
    };
    for both in [false, true] {
        let mut s = open();
        let key = Key::new(&worktree(&s.repo), "other", "main").unwrap();
        let hook = |name, event| text(&claude(&s.repo, name, event, as_other(event)));
        hook("session-start", "SessionStart");
        hook("user-prompt-submit", "UserPromptSubmit");
        let event = if both { "Stop" } else { "UserPromptSubmit" };
        let mut other =
            Waiter::hook(&s.repo, "waiter", event, LONG, as_other(event)).settled(&s.repo, event);
        let frozen = s.cut_off();
        if both {
            assert!(hook("stop", "Stop").is_empty());
        }
        drop(frozen);
        s.ends_late();
        let idle = || turn(&s.repo, &key).1.idle.is_some();
        if both {
            until("the other late end", &s.repo, idle);
        }
        s.gate = None;
        woke(finish(&mut s.waiter));
        s.told_no_more();
        if both {
            woke(finish(&mut other));
        } else {
            assert!(!idle() && alive(&mut other));
            assert!(hook("post-tool-batch", "PostToolBatch").contains(NEWS));
        }
        assert!(!hook("post-tool-batch", "PostToolBatch").contains(NEWS));
    }
}
