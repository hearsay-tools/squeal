use super::*;
use crate::socket::native::{self, Route};

fn missing() -> Operation {
    Operation::Admit {
        engine: None,
        prior: Prior::Missing,
    }
}

fn pending() -> (Fixture, Hook) {
    let f = Fixture::new();
    fs::write(
        f.settings.root.join("squeal.config.json"),
        r#"{"stop":{"waitMs":1500}}"#,
    )
    .unwrap();
    stopped(&f);
    write(&f, PENDING);
    (f, main(false))
}

#[test]
fn peer_grace_ends_once_without_a_receipt() {
    let (f, h) = pending();
    let wait = parked(&f, &h);
    assert!(turn(&f, &h).is_none());
    write(&f, "DELETE FROM main.test_file_keys");
    let poll = Hook {
        action: Action::Poll(wait),
        ..h.clone()
    };
    let (route, reply) = native_hook(&f, &poll, Operation::Observe).unwrap();
    assert!(matches!(route, Route::History(_)));
    paid(&f.service.scratch, key(&f, &h), reply);
    assert!(native_hook(&f, &poll, Operation::Observe).is_err());
    assert!(native_hook(&f, &h, missing()).is_err());
}

fn paid(scratch: &crate::scratch::Scratch, key: Key, reply: Reply) {
    let Reply::Answer {
        generation: Some(g),
        report: None,
        answer: Answer::Silent,
    } = reply
    else {
        panic!("expected immediate End")
    };
    writer::snapshot(scratch, StoreKind::Main, |tx| {
        let c = key.resolve(tx)?.unwrap();
        assert!(c.generation() == &g);
        assert!(c.turn(tx)?.idle.is_some());
        assert!(crate::context::owed(tx, &c)?.is_none());
        Ok(())
    })
    .unwrap();
}

// This script runs once, under the probe's own process deadline. Let the test
// inspect authority after the driver has returned Tree but before it resumes.
fn gate(f: &mut Fixture) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let dir = f.settings.root.parent().unwrap().to_owned();
    f.settings.git = dir.join("git");
    fs::write(
        &f.settings.git,
        r#"#!/bin/sh
umask 077
echo "$1" >> ../entered
n=0
while ! test -f ../released; do
    n=$((n+1))
    test "$n" -le 80 || exit 1
    sleep 0.01
done
exec /usr/bin/git "$@"
"#,
    )
    .unwrap();
    fs::set_permissions(&f.settings.git, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(
        f.settings.root.join("squeal.config.json"),
        r#"{"stop":{"waitMs":1500},"checks":[{"name":"suite","runner":"vitest","at":"stop"}]}"#,
    )
    .unwrap();
    dir
}

#[test]
fn private_git_returns_only_the_committed_opening() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let mut f = Fixture::new();
    let dir = gate(&mut f);
    stopped(&f);
    let h = main(false);
    let key = key(&f, &h);
    let scratch = f.service.scratch.clone();
    let request = Request::Native {
        settings: f.settings.clone(),
        hook: h,
        op: missing(),
    };
    let _dir = std::mem::replace(&mut f._tmp, tempfile::tempdir().unwrap());
    drop(f);
    let token = "0".repeat(32);
    let (frame, offer) = thread::scope(|s| {
        let fast = s.spawn(|| crate::service::private::dispatch(&scratch, &token, &request, end()));
        wait(|| dir.join("entered").exists() || fast.is_finished());
        assert!(dir.join("entered").exists());
        drop(crate::launch::ServerGuard::acquire(&scratch).unwrap());
        fs::write(dir.join("released"), "").unwrap();
        fast.join().unwrap().unwrap()
    });
    assert_eq!(fs::read_to_string(dir.join("entered")).unwrap(), "status\n");
    assert!(offer.is_none());
    let Native::Hook {
        route: Route::Private,
        reply,
    } = native::decode_reply(&token, &request, &frame[4..])
        .unwrap()
        .unwrap()
    else {
        panic!("expected private answer")
    };
    paid(&scratch, key, reply);
}

fn parked(f: &Fixture, h: &Hook) -> squeal_hooks::WaitId {
    let (
        Route::Unbound,
        Reply::Pending {
            wait,
            retry_ms: 1..=100,
        },
    ) = native_hook(f, h, missing()).unwrap()
    else {
        panic!("expected grace")
    };
    wait
}

#[test]
fn grace_cannot_reopen_after_aba_launch_policy_or_peer_movement() {
    for change in ["aba", "launch", "policy", "peer", "engine"] {
        let (f, mut h) = pending();
        h.action = Action::Poll(parked(&f, &h));
        write(&f, "DELETE FROM main.test_file_keys");
        match change {
            "aba" => {
                let k = key(&f, &h);
                let mut ticket = f.service.writers[0]
                    .submit(Job::new("aba", Priority::Edit, move |tx| {
                        let facts = crate::consumers::Facts::new(73, Harness::Codex);
                        let pin = crate::consumers::open_at_stop(tx, &k, &facts)?.unwrap();
                        pin.end(tx, 73)
                    }))
                    .unwrap();
                wait(|| match ticket.poll() {
                    None => false,
                    Some(writer::Completion::Committed(true)) => true,
                    _ => panic!("failed to replace and end"),
                });
            }
            "launch" => write(&f, "DELETE FROM meta WHERE key='daemon-stopped:@id'"),
            "policy" => fs::write(f.settings.root.join("squeal.config.json"), "{}").unwrap(),
            "peer" => {
                let id = f.register();
                f.service.unregister(&f.settings.root, &id, end()).unwrap();
            }
            _ => {
                f.register();
            }
        }
        assert!(
            matches!(
                native_hook(&f, &h, Operation::Observe),
                Err(Refusal::Conflict | Refusal::Unavailable)
            ),
            "{change}"
        );
        assert_eq!(
            native_hook(&f, &h, Operation::Observe).err(),
            Some(Refusal::Conflict)
        );
        assert!(turn(&f, &h).is_none());
    }
}

#[test]
fn cancelled_expired_or_oversized_missing_call_cannot_open() {
    let (mut f, mut h) = pending();
    let id = parked(&f, &h);
    let mut control = h.clone();
    control.action = Action::Cancel(id.clone());
    let (route, reply) = native_hook(&f, &control, Operation::Observe).unwrap();
    assert!(route == Route::Unbound && reply.matches_control(&control.action));
    control.action = Action::Poll(id);
    write(&f, "DELETE FROM main.test_file_keys");
    assert_eq!(
        native_hook(&f, &control, Operation::Observe).err(),
        Some(Refusal::Conflict)
    );
    let Action::Prepare(p) = &mut h.action else {
        unreachable!()
    };
    p.started_ms -= 2001;
    assert_eq!(
        native_hook(&f, &h, missing()).err(),
        Some(Refusal::Unavailable)
    );
    f.settings
        .env
        .insert("X".into(), "x".repeat(256 * 1024 - 64).into());
    assert!(f.settings.check_size().is_ok());
    assert_eq!(
        native_hook(&f, &main(false), missing()).err(),
        Some(Refusal::TooLarge)
    );
    assert!(turn(&f, &h).is_none());
}

#[test]
fn cancellation_during_git_beats_the_checked_out_poll_before_open() {
    let (mut f, mut h) = pending();
    let dir = gate(&mut f);
    let id = parked(&f, &h);
    write(&f, "DELETE FROM main.test_file_keys");
    let poll = Hook {
        action: Action::Poll(id.clone()),
        ..h.clone()
    };
    h.action = Action::Cancel(id);
    let submitted = f.service.writers[0].stats().submitted;
    thread::scope(|s| {
        let fast = s.spawn(|| native_hook(&f, &poll, Operation::Observe));
        wait(|| dir.join("entered").exists() || fast.is_finished());
        assert!(dir.join("entered").exists());
        let (route, reply) = native_hook(&f, &h, Operation::Observe).unwrap();
        assert!(route == Route::Unbound && reply.matches_control(&h.action));
        fs::write(dir.join("released"), "").unwrap();
        assert_eq!(fast.join().unwrap().err(), Some(Refusal::Conflict));
    });
    assert_eq!(fs::read_to_string(dir.join("entered")).unwrap(), "status\n");
    assert_eq!(f.service.writers[0].stats().submitted, submitted);
    assert!(turn(&f, &h).is_none());
}
