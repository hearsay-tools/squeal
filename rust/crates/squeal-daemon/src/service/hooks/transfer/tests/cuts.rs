use super::*;

fn slots(c: &Case) -> i64 {
    writer::snapshot(&c.service.scratch, StoreKind::Main, |tx| {
        tx.query_row(
            "SELECT count(*) FROM meta WHERE key GLOB 'dev.observer:*'",
            [],
            |r| r.get(0),
        )
    })
    .unwrap()
}

#[test]
fn peer_open_can_finish_on_first_engine_but_engine_open_cannot_change_target() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    for first in [false, true] {
        let c = Case::new();
        let engine = first.then(|| c.register());
        let nonce = c.open_on(engine.as_deref(), end()).unwrap();
        if let Some(id) = &engine {
            c.service.unregister(&c.settings.root, id, end()).unwrap();
        }
        let id = c.register();
        let (retained, _, by) = c
            .transfers
            .finish(SERVER, nonce, Some((c.b, &c.bytes)))
            .unwrap();
        assert_eq!(retained.engine, engine);
        let result = c.engine(&id, by, |ctx| retained.check(ctx));
        assert_eq!(
            result,
            if first {
                Err(Refusal::Conflict)
            } else {
                Ok(())
            }
        );
    }
}

#[test]
fn changed_policy_and_turn_are_checked_at_readmission() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    for policy in [true, false] {
        let c = Case::new();
        let nonce = c.open(end()).unwrap();
        if policy {
            fs::write(
                c.settings.root.join("squeal.config.json"),
                r#"{"checks":[{"name":"other","runner":"nodeTest","at":"stop"}]}"#,
            )
            .unwrap();
        } else {
            c.peer(end(), |ctx| {
                let (consumer, pin) = ctx.pins.as_ref().unwrap();
                let next = ctx
                    .book
                    .immediate(pin, consumer, settlement::Action::Prompt, end(), |_| {
                        Ok(true)
                    })
                    .unwrap();
                ctx.advance(next)
            })
            .unwrap();
        }
        assert!(matches!(c.finish(nonce), Err(Refusal::Conflict)));
        assert!(c.finish(nonce).is_err());
    }
}

#[test]
fn malformed_cancelled_or_foreign_finish_cannot_be_replayed() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    for attempt in 0..3 {
        let c = Case::new();
        let nonce = c.open(end()).unwrap();
        match attempt {
            0 => assert!(matches!(
                c.transfers.finish(SERVER, nonce, None),
                Err(Refusal::Invalid)
            )),
            1 => assert!(c.transfers.cancel(nonce)),
            _ => assert!(
                c.transfers
                    .finish(&"b".repeat(32), nonce, Some((c.b, &c.bytes)))
                    .is_err()
            ),
        }
        assert!(c.finish(nonce).is_err());
        assert_eq!(slots(&c), 0);
    }
}

#[test]
fn refused_burn_does_not_issue_an_echo_or_remove_the_slot() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let mut c = Case::new();
    c.a[0] ^= 1;
    assert!(matches!(c.open(end()), Err(Refusal::Conflict)));
    assert_eq!(slots(&c), 1);
}

// A Main job drops its captures after COMMIT but before ticket delivery.
// This cuts only this test's reply, with no delay inside SQLite.
pub(in crate::service::hooks::transfer) struct Ack(std::sync::mpsc::Receiver<()>);
thread_local! {
    pub(in crate::service::hooks::transfer) static CUT: std::cell::Cell<Option<Ack>> = const { std::cell::Cell::new(None) };
}
impl Drop for Ack {
    fn drop(&mut self) {
        let _ = self.0.recv_timeout(Duration::from_secs(5));
    }
}

#[test]
fn lost_writer_ack_never_creates_a_challenge_even_after_commit() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let c = Case::new();
    let (release, wait) = std::sync::mpsc::channel();
    CUT.set(Some(Ack(wait)));
    let response = c.open(Instant::now() + Duration::from_millis(500));
    assert!(matches!(response, Err(Refusal::Unavailable)));
    assert_eq!(slots(&c), 0);
    release.send(()).unwrap();
    // The old pin stays quarantined. Even a fresh book cannot redeem a.
    assert!(matches!(c.open(end()), Err(Refusal::Busy)));
    let id = c.register();
    assert!(matches!(
        c.open_on(Some(&id), end()),
        Err(Refusal::Conflict)
    ));
}

#[test]
fn actual_wait_required_at_both_admissions() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    for burn_first in [false, true] {
        let c = Case::new();
        let nonce = burn_first.then(|| c.open(end()).unwrap());
        let job = Job::new(
            squeal_keys::files::worktree_id(c.settings.root.to_str().unwrap()),
            Priority::Edit,
            |tx| tx.execute("DELETE FROM meta WHERE key GLOB 'stop-wait:*'", []),
        );
        let mut ticket = c.service.writers[0].submit(job).unwrap();
        repo::wait(|| match ticket.poll() {
            None => false,
            Some(Completion::Committed(1)) => true,
            _ => panic!("fixture wait not removed"),
        });
        if let Some(n) = nonce {
            assert!(matches!(c.finish(n), Err(Refusal::Conflict)));
        } else {
            let before = c.service.writers[0].stats().submitted;
            assert!(matches!(c.open(end()), Err(Refusal::Conflict)));
            assert_eq!(c.service.writers[0].stats().submitted, before);
        }
        assert_eq!(slots(&c), i64::from(!burn_first));
    }
}
