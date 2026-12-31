use super::*;
use crate::service::hooks::drive::{FirstResume, FirstStep};

fn delayed_first() -> (Fixture, Hook, FirstResume) {
    let f = Fixture::new();
    fs::write(
        f.settings.root.join("squeal.config.json"),
        r#"{"stop":{"waitMs":1500}}"#,
    )
    .unwrap();
    stopped(&f);
    write(&f, PENDING);
    let h = main(false);
    let FirstStep::Delay(state, 1..=100) = peer(&f, &h, |ctx| {
        ctx.recorded_first(&h, &Prior::Missing, None, || panic!("early win"))
    })
    .unwrap() else {
        panic!("missing grace")
    };
    assert!(turn(&f, &h).is_none());
    write(&f, "DELETE FROM main.test_file_keys");
    (f, h, state)
}

#[test]
fn cancel_after_pending_grace_leaves_no_registration() {
    let (f, h, state) = delayed_first();
    let result = peer(&f, &h, |ctx| {
        ctx.recorded_first(&h, &Prior::Missing, Some(state), || Err(Refusal::Busy))
    });
    assert!(matches!(result, Err(Refusal::Busy)));
    assert!(turn(&f, &h).is_none());
}

#[test]
fn private_git_releases_lifetime_then_ends_on_the_original_clock_without_debt() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let mut f = Fixture::new();
    fs::write(
        f.settings.root.join("squeal.config.json"),
        r#"{"checks":[{"name":"suite","runner":"vitest","at":"stop"}]}"#,
    )
    .unwrap();
    stopped(&f);
    let key = key(&f, &main(false));
    let scratch = f.service.scratch.clone();
    let settings = f.settings.clone();
    let _dir = std::mem::replace(&mut f._tmp, tempfile::tempdir().unwrap());
    drop(f);
    let open = || Private::<hooks::Continuation>::open(&scratch, &settings.root, end()).unwrap();
    let mut owner = open();
    let h = main(false);
    let (probe, deadline) = owner
        .with_call(&settings, &h, None, |ctx| {
            let FirstStep::Tree(probe, by) =
                ctx.recorded_first(&h, &Prior::Missing, None, || panic!("early win"))?
            else {
                panic!("expected Git");
            };
            assert_eq!(by + Duration::from_millis(750), ctx.deadline);
            Ok((probe, ctx.deadline))
        })
        .unwrap();
    owner.close().unwrap();
    let state = probe.outside(&scratch, &settings).unwrap();
    assert!((size_of_val(&state) + 21..1024).contains(&state.retention()));
    let mut owner = open();
    let mut won = false;
    owner
        .with_call(&settings, &h, None, |ctx| {
            let FirstStep::Done(reply) =
                ctx.recorded_first(&h, &Prior::Missing, Some(state), || {
                    won = true;
                    Ok(())
                })?
            else {
                panic!("second probe");
            };
            assert!(won);
            assert_eq!(deadline, ctx.deadline);
            let c = &ctx.pins.as_ref().unwrap().0;
            assert!(
                matches!(&reply, Reply::Answer {generation:Some(g), ..} if g == c.generation())
            );
            silent(reply);
            Ok(())
        })
        .unwrap();
    owner.close().unwrap();
    writer::snapshot(&scratch, StoreKind::Main, |tx| {
        let c = key.resolve(tx)?.unwrap();
        assert!(crate::context::owed(tx, &c)?.is_none());
        let turn = c.turn(tx)?;
        assert_eq!(turn.holds, 0);
        assert!(turn.idle.unwrap().handoff_at.is_some());
        Ok(())
    })
    .unwrap();
}

#[test]
fn only_a_missing_nonquiet_main_under_checked_stop_can_win() {
    let f = Fixture::new();
    let h = main(false);
    let call = |h: &Hook, prior| {
        peer(&f, h, |ctx| {
            ctx.recorded_first(h, prior, None, || panic!("ineligible"))
        })
    };
    assert!(matches!(
        call(&h, &Prior::Missing),
        Err(Refusal::Unavailable)
    ));
    stopped(&f);
    assert!(matches!(
        call(&main(true), &Prior::Missing),
        Err(Refusal::Invalid)
    ));
    assert!(matches!(call(&h, &Prior::Paired), Err(Refusal::Invalid)));
    let child = stop(
        "child",
        Event::SubagentStop {
            active: false,
            fork: false,
        },
    );
    assert!(matches!(
        call(&child, &Prior::Missing),
        Err(Refusal::Invalid)
    ));
    assert!(turn(&f, &h).is_none());
    peer(&f, &h, |ctx| in_turn(ctx, &h, || {})).unwrap();
    let expected = prior(&f, &h);
    assert!(matches!(call(&h, &Prior::Missing), Err(Refusal::Conflict)));
    assert!(prior(&f, &h) == expected);
}

fn committed(f: &Fixture, job: Job<()>) {
    let mut ticket = f.service.writers[0].submit(job).unwrap();
    wait(|| match ticket.poll() {
        None => false,
        Some(writer::Completion::Committed(())) => true,
        _ => panic!("expected a committed Main change"),
    });
}

#[test]
fn open_end_at_the_same_ms_without_a_peer_epoch_change_invalidates_grace() {
    use crate::consumers::{Facts, open_at_stop};
    let (f, h, state) = delayed_first();
    let key = key(&f, &h);
    committed(
        &f,
        Job::new("aba", Priority::Edit, move |tx| {
            let c = open_at_stop(tx, &key, &Facts::new(73, Harness::Codex))?.unwrap();
            assert!(c.end(tx, 73)?);
            Ok(())
        }),
    );
    let result = peer(&f, &h, |ctx| {
        ctx.recorded_first(&h, &Prior::Missing, Some(state), || panic!("ABA won"))
    });
    assert!(matches!(result, Err(Refusal::Conflict)));
    assert!(turn(&f, &h).is_none());
}

#[test]
fn grace_cannot_restart_on_new_inputs_policy_or_peer() {
    for change in ["event", "policy", "peer", "stop"] {
        let (f, mut h, state) = delayed_first();
        match change {
            "event" => {
                let Action::Prepare(p) = &mut h.action else {
                    unreachable!()
                };
                p.started_ms -= 1;
            }
            "policy" => fs::write(f.settings.root.join("squeal.config.json"), "{}").unwrap(),
            "peer" => {
                let id = f.register();
                f.service.unregister(&f.settings.root, &id, end()).unwrap();
            }
            _ => write(&f, "DELETE FROM meta WHERE key='daemon-stopped:@id'"),
        }
        let result = peer(&f, &h, |ctx| {
            ctx.recorded_first(&h, &Prior::Missing, Some(state), || {
                panic!("changed {change}")
            })
        });
        assert!(
            matches!(result, Err(Refusal::Conflict | Refusal::Unavailable)),
            "{change}"
        );
        assert!(turn(&f, &h).is_none());
    }
}

#[test]
fn accepted_prior_drains_but_changed_stop_prevents_first_submission() {
    let f = registered(&main(false));
    stopped(&f);
    let h = main(false);
    let result = peer(&f, &h, |ctx| {
        let (c, pin) = ctx.pins.as_ref().unwrap();
        let lease = ctx.book.reserve(pin, end()).unwrap();
        let (release, rx) = mpsc::sync_channel(1);
        let (ready, entered) = mpsc::sync_channel(1);
        drop(
            ctx.book
                .submit(&lease, StoreKind::Lint, move |tx| {
                    ready.send(()).unwrap();
                    rx.recv_timeout(Duration::from_secs(5)).unwrap();
                    tx.execute("INSERT INTO meta VALUES('admitted','1')", [])
                })
                .unwrap(),
        );
        entered.recv_timeout(Duration::from_secs(3)).unwrap();
        // Force a stale enrollment: the durable consumer departed but an
        // earlier accepted side write still needs the real peer drain.
        let old = c.clone();
        committed(
            &f,
            Job::new("depart", Priority::Edit, move |tx| {
                assert!(old.end(tx, old.registered_at())?);
                Ok(())
            }),
        );
        let h = main(false);
        let lint = f.service.writers[2].stats().submitted;
        thread::scope(|scope| {
            let opening = scope.spawn(|| {
                peer(&f, &h, |next| {
                    next.recorded_first(&h, &Prior::Missing, None, || Ok(()))
                })
            });
            wait(|| f.service.writers[2].stats().submitted > lint);
            assert_eq!(ctx.book.current(pin), Err(receipts::Error::Stale));
            assert!(!opening.is_finished());
            assert_eq!(ctx.book.release(lease), Err(receipts::Error::Stale));
            write(&f, "DELETE FROM meta WHERE key='daemon-stopped:@id'");
            let submitted = f.service.writers[0].stats().submitted;
            release.send(()).unwrap();
            assert!(matches!(opening.join().unwrap(), Err(Refusal::Unavailable)));
            assert_eq!(f.service.writers[0].stats().submitted, submitted);
        });
        Ok(())
    });
    assert!(result.is_err());
    assert!(turn(&f, &h).is_none());
    writer::snapshot(&f.service.scratch, StoreKind::Lint, |tx| {
        let count: i64 =
            tx.query_row("SELECT count(*) FROM meta WHERE key='admitted'", [], |r| {
                r.get(0)
            })?;
        assert_eq!(count, 1);
        Ok(())
    })
    .unwrap();
}

#[test]
fn a_queued_presence_change_before_open_is_caught_only_by_the_main_guard() {
    let f = Fixture::new();
    let h = main(false);
    stopped(&f);
    let release = f.stall();
    let writer = &f.service.writers[0];
    let mut change = writer
        .submit(Job::new("clear", Priority::Edit, |tx| {
            tx.execute("DELETE FROM meta WHERE key LIKE 'daemon-stopped:%'", [])
        }))
        .unwrap();
    let before = writer.stats().submitted;
    thread::scope(|scope| {
        let opening = scope.spawn(|| {
            peer(&f, &h, |ctx| {
                ctx.recorded_first(&h, &Prior::Missing, None, || Ok(()))
            })
        });
        wait(|| writer.stats().submitted > before);
        release.send(()).unwrap();
        assert!(matches!(opening.join().unwrap(), Err(Refusal::Failed)));
    });
    assert!(matches!(
        change.poll(),
        Some(writer::Completion::Committed(1))
    ));
    assert!(turn(&f, &h).is_none());
}
