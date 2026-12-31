//! 032-229. Exercise the pause and vote boundaries in a dedicated process:
//! no other libtest fork can retain an entry or lifetime descriptor.
use super::*;
use crate::{
    consumers::{self, Facts},
    socket::{
        Refusal,
        native::{Prior, Stamp},
    },
    writer::{Completion, Job, Priority},
};
use squeal_hooks::{Answer, Reply as HookReply};
use std::{ops::ControlFlow::Continue, sync::mpsc};

fn fixture(run: fn(&Scratch, &Path, Stamp)) {
    if let Some(root) = std::env::var_os(ROOT) {
        let root = Path::new(&root);
        let policy = r#"{"complexity":{"enabled":false},
            "checks":[{"name":"suite","runner":"vitest","at":"stop"}]}"#;
        fs::write(root.join("squeal.config.json"), policy).unwrap();
        let scratch = Scratch::initialize(root).unwrap();
        let id = worktree_id_of_real_path(root.to_str().unwrap());
        let guard = ServerGuard::acquire(&scratch).unwrap();
        let writers = Writers::open(&scratch).unwrap();
        let job = Job::new("register", Priority::Edit, move |tx| {
            let key = Key::new(&id, "s", "main").unwrap();
            let opened = consumers::open(
                tx,
                &key,
                &Origin::InTurn { primed: true },
                &Facts::new(1, Harness::Codex),
            )?;
            tx.execute(
                "INSERT INTO main.test_file_keys VALUES(?1,'app','x.test.mjs','K',0,'queued')",
                [&id],
            )?;
            Ok(opened.consumer.turn_stamp(tx)?.stamp(None))
        });
        let mut ticket = writers.writer(StoreKind::Main).submit(job).unwrap();
        writers.close().unwrap();
        drop(guard);
        let Some(Completion::Committed(stamp)) = ticket.poll() else {
            panic!("registration")
        };
        run(&scratch, root, stamp);
        fs::write(root.join("done"), []).unwrap();
        return;
    }
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let mut child = child(&root);
    wait_for(&mut child, || false);
    assert!(child.wait().unwrap().success() && root.join("done").exists());
}

fn codex(root: &Path, op: Operation, event: Event) -> Request {
    let mut request = request(settings(root), op, event);
    let Request::Native { hook, .. } = &mut request else {
        unreachable!()
    };
    hook.harness = Harness::Codex;
    request
}

fn record(scratch: &Scratch, root: &Path, expected: Stamp) {
    let op = Operation::RecordWait {
        engine: None,
        expected: expected.clone(),
    };
    let request = codex(root, op, Event::StopSlow { guarded: false });
    let reply = dispatch(scratch, &request, end()).unwrap();
    assert!(matches!(reply, Reply::Prelude { eligible: false, stamp: Some(s) } if s == expected));
}

// Quiet Codex with open work and no registered HEAD goes straight to
// record grace. Hold the last millisecond open until Slow has committed.
fn last_millisecond(scratch: &Scratch, root: &Path, stamp: &Stamp, slow: impl FnOnce()) -> Reply {
    use private::grace::{ELAPSED, GATE, Gate};
    let fast = codex(
        root,
        Operation::Admit {
            engine: None,
            prior: Prior::Expected(stamp.clone()),
        },
        Event::Stop {
            active: true,
            guarded: false,
        },
    );
    let by = end();
    thread::scope(|scope| {
        let (paused, delay) = mpsc::channel();
        let (advance, resume) = mpsc::channel();
        let worker = scope.spawn(move || {
            ELAPSED.set(Some(499));
            GATE.set(Some(Gate { paused, resume }));
            dispatch(scratch, &fast, by)
        });
        let remaining = || by.saturating_duration_since(Instant::now());
        let (ms, deadline) = delay.recv_timeout(remaining()).unwrap_or_else(|e| {
            panic!("expected Delay at +499ms: {e}, {:?} remaining", remaining())
        });
        assert_eq!(ms, 1, "Delay at +499ms, {:?} remaining", remaining());
        let dir = fs::File::open(scratch.lifetime_lock().unwrap().parent().unwrap()).unwrap();
        dir.try_lock().unwrap_or_else(|e| {
            panic!(
                "Fast retained entry during Delay: {e}, {:?} remaining",
                remaining()
            )
        });
        drop(dir);
        eprintln!(
            "Delay({ms}) at +499ms, entry released, {:?} remaining",
            deadline.saturating_duration_since(Instant::now())
        );
        slow();
        advance.send(500).unwrap();
        worker.join().unwrap().unwrap()
    })
}

#[test]
fn unrecorded_fast_blocks_at_500_ms() {
    fixture(|scratch, root, stamp| {
        let reply = last_millisecond(scratch, root, &stamp, || {});
        assert!(matches!(
            reply,
            Reply::Hook {
                reply: HookReply::Answer {
                    report: None,
                    answer: Answer::Block(_),
                    ..
                },
                ..
            }
        ));
        writer::snapshot(scratch, StoreKind::Main, |tx| {
            let id = worktree_id_of_real_path(root.to_str().unwrap());
            let c = Key::new(&id, "s", "main").unwrap().resolve(tx)?.unwrap();
            assert!(!c.read(tx, Slot::StopWait)?.waits(Harness::Codex));
            assert_eq!(c.turn(tx)?.holds, 1);
            Ok(())
        })
        .unwrap();
    });
}

#[test]
fn slow_enters_during_fast_record_grace_before_end() {
    fixture(|scratch, root, stamp| {
        let reply = last_millisecond(scratch, root, &stamp, || {
            record(scratch, root, stamp.clone())
        });
        assert!(matches!(
            reply,
            Reply::Hook {
                reply: HookReply::Answer {
                    report: None,
                    answer: Answer::Silent,
                    ..
                },
                ..
            }
        ));
        writer::snapshot(scratch, StoreKind::Main, |tx| {
            let id = worktree_id_of_real_path(root.to_str().unwrap());
            let c = Key::new(&id, "s", "main").unwrap().resolve(tx)?.unwrap();
            assert!(c.turn_stamp(tx)?.stamp(None) == stamp);
            let turn = c.turn(tx)?;
            assert!(c.read(tx, Slot::StopWait)?.waits(Harness::Codex));
            assert!(turn.idle.unwrap().handoff_at.is_some());
            assert_eq!(turn.holds, 0);
            Ok(())
        })
        .unwrap();
    });
}

#[test]
fn private_step_admission_is_bounded_and_only_lifetime_revokes_an_unrelated_vote() {
    fixture(|scratch, root, stamp| {
        let op = Operation::Admit {
            engine: None,
            prior: Prior::Expected(stamp.clone()),
        };
        let slow = codex(root, op, Event::StopSlow { guarded: false });
        let packet = private::Packet::new(scratch, TOKEN, &slow).unwrap();
        let by = Instant::now() + Duration::from_secs(60);
        let start = Instant::now();
        let Continue(((), limit)) = packet
            .admit_step_checked(
                by,
                || false,
                |ctx| {
                    assert!(ctx.deadline <= end());
                    let lock = scratch.lifetime_lock().unwrap();
                    let dir = fs::File::open(lock.parent().unwrap()).unwrap();
                    assert!(matches!(dir.try_lock(), Err(fs::TryLockError::WouldBlock)));
                    Ok(Continue(()))
                },
            )
            .unwrap()
        else {
            panic!("unexpected terminal")
        };
        assert!(limit >= start + Duration::from_secs(2) && limit <= end());

        let g = register(scratch, root, "other");
        let s = settings(root);
        let mut collect = request(
            s.clone(),
            Operation::Admit {
                engine: None,
                prior: Prior::Paired,
            },
            Event::Start {
                source: Some("resume".into()),
            },
        );
        let Request::Native { hook, .. } = &mut collect else {
            unreachable!()
        };
        hook.session = "other".into();
        let Action::Prepare(p) = &mut hook.action else {
            unreachable!()
        };
        p.generation = Some(g.clone());
        let (frame, offer) = private::dispatch(scratch, TOKEN, &collect, end()).unwrap();
        let Reply::Hook {
            reply:
                HookReply::Answer {
                    report: Some(report),
                    ..
                },
            ..
        } = native::decode_reply(TOKEN, &collect, &frame[4..])
            .unwrap()
            .unwrap()
        else {
            panic!("missing offer")
        };
        let mut vote = main_hook(Action::Verdict {
            report,
            accepted: true,
        });
        vote.session = "other".into();
        let vote = Request::Native {
            settings: s,
            op: Operation::PrivateVerdict,
            hook: vote,
        };
        let witness = scratch.socket().unwrap().with_extension("suspended");
        let mut checks = 0;
        assert!(matches!(
            packet.admit_step_checked::<()>(
                by,
                || {
                    checks += 1;
                    checks == 2
                },
                |_| panic!("cancelled")
            ),
            Err(Refusal::Unavailable)
        ));
        assert_eq!(checks, 2);
        assert!(witness.exists());
        record(scratch, root, stamp);
        assert!(!witness.exists());
        assert!(matches!(
            offer.unwrap().verdict(scratch, &collect, &vote, end()),
            Err(Refusal::Unavailable)
        ));
        writer::snapshot(scratch, StoreKind::Main, |tx| {
            let id = worktree_id_of_real_path(root.to_str().unwrap());
            let c = Key::new(&id, "other", "main")
                .unwrap()
                .resolve(tx)?
                .unwrap();
            assert!(c.generation() == &g && c.read(tx, Slot::RegistrationOwed)?.primer().is_some());
            Ok(())
        })
        .unwrap();
    });
}

/// SQLite's plain busy, as when the other Stop hook opens or closes
/// the store. `wait` names a later time only right before its quiet look. The
/// call after that is its own check, and the next one is before it reads again.
#[test]
fn a_store_that_is_locked_during_the_quiet_look_does_not_end_the_wait() {
    #[derive(Default)]
    struct Peer {
        holds: Option<rusqlite::Connection>,
        checks: u32,
        looks: u32,
    }
    fixture(|scratch, root, stamp| {
        let op = Operation::Admit {
            engine: None,
            prior: Prior::Expected(stamp),
        };
        let slow = codex(root, op, Event::StopSlow { guarded: false });
        let peer = std::sync::Arc::new(std::sync::Mutex::new(Peer::default()));
        let (link, store) = (peer.clone(), scratch.clone());
        let result = private::wait(scratch, TOKEN, &slow, &mut end(), move |until| {
            let mut peer = link.lock().unwrap();
            if until > Instant::now() {
                peer.looks += 1;
                if peer.looks == 2 {
                    return false; // It read again and waits. Our caller leaves.
                }
                let db = rusqlite::Connection::open(store.database(StoreKind::Main).unwrap());
                let db = db.unwrap();
                db.execute_batch("PRAGMA locking_mode=EXCLUSIVE; BEGIN IMMEDIATE;")
                    .unwrap();
                peer.holds = Some(db);
                let read = writer::snapshot(&store, StoreKind::Main, |_| Ok(()));
                assert!(writer::busy(&read.unwrap_err()));
            } else if peer.holds.is_some() {
                peer.checks += 1;
                if peer.checks == 2 {
                    peer.holds = None;
                }
            }
            true
        });
        assert!(matches!(result, Err(Refusal::Unavailable)));
        assert_eq!(peer.lock().unwrap().looks, 2, "the wait went on");
    });
}
