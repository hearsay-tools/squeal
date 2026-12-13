#![cfg(feature = "daemon-allocator")]

use squeal_daemon::{
    scratch::Scratch,
    socket::{
        self, Refusal, Request,
        native::{Operation, Prior},
        pair::slow,
    },
};
use squeal_hooks::{Action, Event};
use std::{
    path::Path,
    process::Command,
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

#[path = "pair/fixture.rs"]
mod fixture;
use fixture::Fixture;
const TOKEN: &str = "abcdabcdabcdabcdabcdabcdabcdabcd";
const DEV: &str = env!("CARGO_BIN_EXE_squeal-dev");

#[path = "pair/slow_request.rs"]
mod inputs;
use inputs::slow_request;

#[test]
fn malformed_observer_entry_never_reaches_the_command_driver() {
    let output = Command::new(DEV)
        .env_clear()
        .arg(slow::ENTRY)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(output.stderr.is_empty());
}

#[test]
fn only_the_expected_unguarded_main_slow_reaches_the_refusing_driver() {
    let f = Fixture::new();
    let send = |r: &Request| {
        slow::start(
            Path::new(DEV),
            &f.scratch,
            &f.settings.root,
            TOKEN,
            r,
            Instant::now() + Duration::from_secs(3600),
            &AtomicBool::new(false),
        )
    };
    assert!(matches!(
        send(&slow_request(&f)),
        Ok(Err(Refusal::Unavailable))
    ));
    assert!(send(&f.start()).is_err());
    for wrong in ["missing", "child", "guarded", "engine", "other", "expired"] {
        let mut r = slow_request(&f);
        let Request::Native {
            op: Operation::Admit { engine, prior },
            hook,
            ..
        } = &mut r
        else {
            unreachable!()
        };
        let Action::Prepare(p) = &mut hook.action else {
            unreachable!()
        };
        match wrong {
            "missing" => *prior = Prior::Missing,
            "child" => hook.agent = "child".into(),
            "guarded" => p.event = Event::StopSlow { guarded: true },
            "engine" => *engine = Some(TOKEN.into()),
            "other" => p.event = Event::PostToolUse,
            "expired" => p.started_ms = 1,
            _ => unreachable!(),
        }
        assert!(send(&r).is_err(), "{wrong}");
    }
    assert!(!f.scratch.socket().unwrap().exists());
    for kind in squeal_store::StoreKind::ALL {
        assert_eq!(
            f.scratch.database(kind).unwrap().metadata().unwrap().len(),
            0
        );
    }
}

#[path = "pair/slow_peer.rs"]
mod peer;
