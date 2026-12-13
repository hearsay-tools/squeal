#![cfg(all(feature = "daemon-allocator", target_os = "linux"))]

// Reuse 032-70's subreaper, paired clone, controlled producer and polling.
#[path = "live/children.rs"]
#[allow(dead_code)]
mod children;
#[path = "hook_process/command.rs"]
mod command;
#[path = "hook_process/fixture.rs"]
mod fixture;
#[path = "live/fixture.rs"]
#[allow(dead_code)]
mod producer;

use command::{git, run};
use fixture::{Live, Pair};
use squeal_daemon::{
    VERSION,
    consumers::{self, Key, Pin, Slot},
    context,
    launch::ServerGuard,
    writer,
};
use squeal_hooks::Harness::{self, Codex};
use squeal_json::{Value, object};
use squeal_store::StoreKind;
use squeal_text::daemon::Daemon;

fn start(pair: &Pair<'_>, source: &str) -> Value {
    object! {"cwd"=>pair.roots[0].name(),"hook_event_name"=>"SessionStart","session_id"=>"session","source"=>source}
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
        match owed.seed.header.daemon.unwrap() {
            Daemon::Alive(h) => {
                assert!(alive);
                assert!(h.last_heartbeat_at <= pin.registered_at() as f64);
            }
            Daemon::Down(h) => {
                assert!(!alive);
                assert!(h.starting_since.is_none());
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

fn empty_start(pair: &mut Pair<'_>) {
    assert!(!consumers::has_store(pair.scratch).unwrap());
    let mut call = pair.native(0, Codex, "session-start", start(pair, "startup"), false);
    pair.launcher.wait(1, &mut call);
    assert!(!consumers::has_store(pair.scratch).unwrap());
    pair.launcher.release();
    let out = call.finish();
    assert_eq!(out.code, 0);
    assert!(out.out.is_empty() && out.err.is_empty());
    let d = pair.connect(1, 0);
    pair.produced(&d, 0, 0, 0);
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        assert_eq!(
            tx.query_row("SELECT count(*) FROM consumers", [], |r| r.get::<_, i64>(0))?,
            0
        );
        Ok(())
    })
    .unwrap();
    pair.shutdown(d);
}

fn lost_start(pair: &mut Pair<'_>, n: usize, source: &str) -> (Live, Pin) {
    let key = pair.key(0, "session", "main");
    let mut call = pair.native(0, Codex, "session-start", start(pair, source), true);
    pair.launcher.wait(n, &mut call);
    // The offline writer has released lifetime, but the launch child holds
    // it and has not execed. No endpoint, Prepare or vote yet.
    assert!(!pair.scratch.socket().unwrap().try_exists().unwrap());
    assert_eq!(
        ServerGuard::acquire(pair.scratch).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    let before = debt(pair, &key, Codex, source == "startup", false);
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
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn empty_start_then_disconnected_startup_and_resume() {
    fixture::with_clone(|pair| {
        empty_start(pair);
        let (first, start) = lost_start(pair, 2, "startup");
        pair.shutdown(first);
        let (d, resume) = lost_start(pair, 3, "resume");
        assert!(start.generation() != resume.generation());
        pair.unregister(&d, 0);
        pair.shutdown(d);
    });
}
