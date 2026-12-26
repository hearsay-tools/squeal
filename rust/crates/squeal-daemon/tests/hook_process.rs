#![cfg(all(
    feature = "daemon-allocator",
    feature = "dev-harness",
    target_os = "linux"
))]

mod common;
#[path = "common/poll.rs"]
mod poll;
#[path = "common/said.rs"]
mod said;
// Reuse 032-70's subreaper, paired clone, controlled producer and polling.
#[path = "live/children.rs"]
#[allow(dead_code)]
mod children;
#[path = "hook_process/command.rs"]
mod command;
#[path = "hook_process/fixture.rs"]
mod fixture;
#[path = "hook_process/layout.rs"]
mod layout;
#[path = "live/fixture.rs"]
#[allow(dead_code)]
mod producer;

#[path = "hook_process/endings.rs"]
mod endings;
#[path = "hook_process/history.rs"]
mod history;
#[path = "hook_process/inputs.rs"]
mod inputs;
#[path = "hook_process/large.rs"]
mod large;
#[path = "hook_process/native.rs"]
mod native;
#[path = "hook_process/opencode.rs"]
mod opencode;
#[path = "hook_process/pi.rs"]
mod pi;

use command::{Sink::*, git, run};
use fixture::{Live, Pair};
use squeal_daemon::{
    VERSION,
    consumers::{self, Key, Pin, Slot},
    context,
    launch::ServerGuard,
    lifecycle, writer,
};
use squeal_hooks::Harness::{self, ClaudeCode, Codex};
use squeal_json::{Value, object};
use squeal_store::StoreKind;
use squeal_text::daemon::Daemon;

fn start(pair: &Pair<'_>, source: &str) -> Value {
    object! {
        "cwd" => pair.roots[0].name(),
        "hook_event_name" => "SessionStart",
        "session_id" => "session",
        "source" => source
    }
}

fn debt(pair: &Pair<'_>, key: &Key, harness: Harness, primer: bool, alive: bool) -> Pin {
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        let pin = key.resolve(tx)?.expect("missing consumer");
        assert_eq!(pin.harness(tx)?, harness);
        assert_eq!(
            pin.read(tx, Slot::Version)?.stored().unwrap().as_str(),
            Some(VERSION)
        );
        assert_eq!(
            pin.read(tx, Slot::Process)?.stored().unwrap()["pid"],
            i64::from(std::process::id())
        );
        let owed = context::owed(tx, &pin)?.expect("lost registration debt");
        assert_eq!(owed.primer, primer);
        lifecycle::lines(tx, &pin, "squeal")?;
        match owed.seed.header.daemon.unwrap() {
            Daemon::Alive(h) => {
                assert!(alive);
                assert!(h.last_heartbeat_at <= pin.registered_at() as f64);
            }
            Daemon::Down(h) => {
                assert!(!alive);
                assert_eq!(h.starting_since, Some(pin.registered_at() as f64));
                assert_eq!(h.start_mark, Some(squeal_text::daemon::StartMark::Spawn));
            }
        }
        assert_eq!(
            key.registration(tx)?.unwrap()["scanned"].as_i64().is_some(),
            alive
        );
        Ok(pin)
    })
    .unwrap()
}

fn empty_start(pair: &mut Pair<'_>) -> Live {
    assert!(!consumers::has_store(pair.scratch).unwrap());
    let mut call = pair.native(0, Codex, "session-start", start(pair, "startup"), Capture);
    pair.launcher.wait(1, &mut call);
    assert!(!consumers::has_store(pair.scratch).unwrap());
    pair.launcher.release();
    let out = call.finish();
    assert_eq!(out.code, 0);
    assert!(out.out.unwrap().is_empty() && out.err.is_empty());
    let d = pair.connect_started(1, 0);
    pair.produced(&d, 0, 0, 0);
    remaining(pair, 0);
    d
}

fn lost_start(pair: &mut Pair<'_>, n: usize, source: &str) -> (Live, Pin) {
    let key = pair.key(0, "session", "main");
    let mut call = pair.native(0, Codex, "session-start", start(pair, source), Disconnect);
    pair.launcher.wait(n, &mut call);
    // The offline writer has released lifetime, but the launch child holds
    // it and has not execed. No endpoint, Prepare or vote yet.
    assert!(!pair.scratch.socket().unwrap().try_exists().unwrap());
    assert_eq!(
        ServerGuard::acquire(pair.scratch).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    let before = debt(pair, &key, Codex, source == "startup", false);
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        assert_eq!(
            before.read(tx, Slot::Revision)?.stored().unwrap().as_i64(),
            Some(1)
        );
        Ok(())
    })
    .unwrap();
    call.disconnect();
    pair.launcher.release();
    let out = call.finish();
    assert_eq!(out.code, 0);
    assert!(out.err.is_empty());
    let d = pair.connect(n, 0);
    let after = debt(pair, &key, Codex, source == "startup", false);
    assert!(before == after, "paired start replaced the generation");
    (d, after)
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn empty_start_then_disconnected_startup_and_resume() {
    fixture::with_clone(|pair| {
        let initial = empty_start(pair);
        pair.roots[0].edit("broken", "before-start");
        pair.produced(&initial, 0, 1, 1);
        pair.shutdown(initial);
        let (first, start) = lost_start(pair, 2, "startup");
        pair.shutdown(first);
        let (d, resume) = lost_start(pair, 3, "resume");
        assert!(start.generation() != resume.generation());
        pair.unregister(&d, 0);
        pair.shutdown(d);
    });
}

fn lost_live(pair: &Pair<'_>, i: usize, host: Harness, entry: &str, payload: Value) {
    let result = pair.native(i, host, entry, payload, Broken).finish();
    assert_eq!(result.code, 0);
    assert!(result.err.is_empty());
}

fn remaining(pair: &Pair<'_>, n: i64) {
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        assert_eq!(
            tx.query_row("SELECT count(*) FROM consumers", [], |r| r.get::<_, i64>(0))?,
            n
        );
        for prefix in ["dev.hook-seed:%", "dev.lifecycle-lines:%"] {
            assert_eq!(
                tx.query_row(
                    "SELECT count(*) FROM meta WHERE key LIKE ?",
                    [prefix],
                    |r| r.get::<_, i64>(0)
                )?,
                n,
                "{prefix}"
            );
        }
        Ok(())
    })
    .unwrap();
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn linked_end_preserves_the_peer_and_both_engines() {
    linked_end(AtEnd::Both);
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn linked_end_after_child_engine_retired() {
    linked_end(AtEnd::ChildRetired);
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn offline_linked_end_never_launches() {
    linked_end(AtEnd::Offline);
}

enum AtEnd {
    Both,
    ChildRetired,
    Offline,
}

fn linked_end(scenario: AtEnd) {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        lost_live(pair, 0, Codex, "session-start", start(pair, "startup"));
        let main = debt(pair, &pair.key(0, "session", "main"), Codex, true, true);
        // Pre-engine open must not borrow the already scanned main's presence.
        lost_live(
            pair,
            1,
            Codex,
            "subagent-start",
            object! {
                "cwd" => pair.roots[1].name(),
                "hook_event_name" => "SubagentStart",
                "session_id" => "session",
                "agent_id" => "child"
            },
        );
        let child = debt(pair, &pair.key(1, "session", "child"), Codex, true, false);
        assert!(main.generation() != child.generation());
        pair.bind(&d, 1);
        assert_ne!(pair.roots[0].reg, pair.roots[1].reg);
        pair.produced(&d, 1, 0, 0);
        lost_live(
            pair,
            1,
            ClaudeCode,
            "session-start",
            object! {
                "cwd" => pair.roots[1].name(),
                "hook_event_name" => "SessionStart",
                "session_id" => "peer",
                "source" => "startup"
            },
        );
        let peer = debt(pair, &pair.key(1, "peer", "main"), ClaudeCode, true, true);
        remaining(pair, 3);
        let live = match scenario {
            AtEnd::Both => Some(d),
            AtEnd::ChildRetired => {
                pair.unregister(&d, 1);
                Some(d)
            }
            AtEnd::Offline => {
                pair.shutdown(d);
                None
            }
        };
        let launches = pair.launcher.launches();
        let commits = |d: &Live| {
            pair.stats(d)["writers"]["main"]["commits"]
                .as_i64()
                .unwrap()
        };
        let before = live.as_ref().map(commits);
        let payload = object! {
            "cwd" => pair.roots[1].name(),
            "hook_event_name" => "SessionEnd",
            "session_id" => "session"
        };
        let end = pair
            .native(1, Codex, "session-end", payload, Capture)
            .finish();
        assert_eq!(end.code, 0);
        assert!(end.out.unwrap().is_empty() && end.err.is_empty());
        assert_eq!(pair.launcher.launches(), launches);
        if let Some(d) = live.as_ref() {
            assert!(commits(d) > before.unwrap());
        }
        writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
            for gone in [&main, &child] {
                assert!(gone.key().resolve(tx)?.is_none());
                assert!(gone.key().registration(tx)?.is_none());
            }
            Ok(())
        })
        .unwrap();
        remaining(pair, 1);
        assert!(debt(pair, peer.key(), ClaudeCode, true, true) == peer);
        if let Some(d) = live {
            pair.unregister(&d, 0);
            if matches!(scenario, AtEnd::Both) {
                pair.roots[1].edit("broken", "survivor");
                pair.produced(&d, 1, 1, 1);
                pair.unregister(&d, 1);
            }
            assert!(pair.stats(&d)["roots"].as_array().unwrap().is_empty());
            pair.shutdown(d);
        }
        assert!(debt(pair, peer.key(), ClaudeCode, true, true) == peer);
    });
}

#[path = "hook_process/shim.rs"]
mod shim;
