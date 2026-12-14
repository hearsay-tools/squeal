use super::*;
use crate::service::{HistoryAccess, HistoryRequest};

const STOP: &str = r#"INSERT INTO meta VALUES('daemon-stopped:'||?,
    '{"at":5,"tree":null,"untilStart":true}')"#;
const BEAT: &str = "UPDATE worktrees SET daemon_heartbeat_at=123 WHERE id=?";

// The writer drops the job's captures after COMMIT. Pause there, outside
// SQL, so the change queued next cannot be seen by the pre-submit recheck.
struct Pause(mpsc::Receiver<()>);
impl Drop for Pause {
    fn drop(&mut self) {
        self.0.recv_timeout(Duration::from_secs(4)).unwrap();
    }
}

fn race(
    ctx: &mut Live<'_>,
    sql: &'static str,
    effect: impl FnOnce(&mut Live<'_>) -> Result<()>,
) -> Result<()> {
    let (c, p) = ctx.pins.clone().unwrap();
    let book = ctx.book;
    let id = ctx.key.identity().worktree_id.clone();
    let evidence = || {
        writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
            Ok((
                c.turn_stamp(tx)?,
                c.turn(tx)?.holds,
                c.read(tx, Slot::Revision)?.stored().cloned(),
            ))
        })
        .unwrap()
    };
    let prior = evidence();
    let (release, rx) = mpsc::sync_channel(1);
    let pause = Pause(rx);
    let _pause = book
        .synchronize(&p, end(), move |_| {
            let _keep = &pause;
            Ok(())
        })
        .unwrap();
    let mut changed = book
        .synchronize(&p, end(), move |tx| tx.execute(sql, [&id]))
        .unwrap();
    let result = thread::scope(|scope| {
        scope.spawn(|| {
            wait(|| book.quiescent(&p) == Err(receipts::Error::Busy));
            release.send(()).unwrap();
        });
        effect(ctx)
    });
    let change = changed.poll();
    assert!(
        matches!(change, Some(writer::Completion::Committed(1))),
        "{change:?}"
    );
    let after = evidence();
    assert!(prior.0 == after.0);
    assert_eq!(prior.1, after.1);
    assert_eq!(prior.2, after.2);
    assert_eq!(result, Err(Refusal::Conflict));
    // The failed transfer consumed no payment or turn and left no lease behind.
    book.release(book.reserve(&p, end()).unwrap()).unwrap();
    result
}

#[test]
fn peer_rejects_a_stop_change_inside_the_immediate_job() {
    let f = Fixture::new();
    let s = &f.service;
    let hook = prepare("main", Some(open(s, &f.settings)));
    let result = HistoryAccess(s).admit(
        &f.settings,
        &hook,
        HistoryRequest::Prepare(None),
        end(),
        |h| {
            race(h.call()?, STOP, |ctx| {
                assert_eq!(
                    immediate(ctx, Write::CountHold { holds: 0 }, |_| Ok(true))?,
                    Applied::Done
                );
                Ok(())
            })?;
            Ok(object! {})
        },
    );
    assert_eq!(result, Err(Refusal::Conflict));
}

fn commit(s: &Service, job: Job<usize>) {
    let mut ticket = s.writers[0].submit(job).unwrap();
    wait(|| match ticket.poll() {
        Some(writer::Completion::Committed(1)) => true,
        None => false,
        other => panic!("expected one change: {other:?}"),
    });
}

#[test]
fn private_rejects_a_retained_beat_change_on_reserved_hold_and_silent_payment() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    for silent in [false, true] {
        let mut f = Fixture::new();
        let settings = f.settings.clone();
        let scratch = f.service.scratch.clone();
        let hook = prepare("main", Some(open(&f.service, &settings)));
        let root = settings.root.to_str().unwrap().to_owned();
        commit(
            &f.service,
            Job::new("fixture", Priority::Edit, move |tx| {
                let id = crate::ledger::register(tx, &root, &format!("{root}/.git"), true, 1)?;
                tx.execute(
                    "UPDATE worktrees SET daemon_heartbeat_at=122 WHERE id=?",
                    [id],
                )
            }),
        );
        // Release all service writers and the lifetime before opening Private.
        let _dir = std::mem::replace(&mut f._tmp, tempfile::tempdir().unwrap());
        drop(f);
        let mut private =
            receipts::Private::<hooks::Continuation>::open(&scratch, &settings.root, end())
                .unwrap();
        let result = private.with_call(&settings, &hook, None, |ctx| {
            let lease = reserve(ctx)?;
            race(ctx, BEAT, |ctx| {
                if silent {
                    let c = &ctx.pins.as_ref().unwrap().0;
                    let mut bundle = Bundle::new(c);
                    bundle.patches.push(
                        writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
                            c.patch(tx, Change::Revision(61))
                        })
                        .unwrap(),
                    );
                    bundle.contact = settlement::Contact::Seen;
                    let reply = Reply::Answer {
                        generation: Some(c.generation().clone()),
                        report: None,
                        answer: Answer::Silent,
                    };
                    lease.silent(ctx, bundle, |_| Ok(true), reply)?;
                } else {
                    assert_eq!(
                        lease.immediate(ctx, Write::CountHold { holds: 0 }, |_| Ok(true))?,
                        Applied::Done
                    );
                }
                Ok(())
            })
        });
        assert_eq!(result, Err(Refusal::Conflict));
        private.close().unwrap();
    }
}

#[test]
fn peer_votes_pay_only_the_accepted_registration_even_after_a_new_stop() {
    let f = Fixture::new();
    let s = &f.service;
    let hook = prepare("main", Some(open(s, &f.settings)));
    let access = HistoryAccess(s);
    for accepted in [false, true] {
        let mut offered = None;
        access
            .admit(
                &f.settings,
                &hook,
                HistoryRequest::Prepare(None),
                end(),
                |h| {
                    let ctx = h.call()?;
                    let reply = hooks::drive(ctx, &hook)?;
                    let Reply::Answer {
                        report: Some(report),
                        answer: Answer::Context(_),
                        ..
                    } = &reply
                    else {
                        panic!("expected an owed registration")
                    };
                    let c = ctx.pins.as_ref().unwrap().0.clone();
                    offered = Some((c, h.epoch().to_owned(), report.clone()));
                    Ok(reply.encode()?)
                },
            )
            .unwrap();
        let (c, epoch, report) = offered.unwrap();
        if accepted {
            let id = c.key().identity().worktree_id.clone();
            commit(
                s,
                Job::new(id.clone(), Priority::Edit, move |tx| {
                    tx.execute(STOP, [&id])
                }),
            );
        }
        let vote = Hook {
            action: Action::Verdict { report, accepted },
            ..hook.clone()
        };
        access
            .admit(
                &f.settings,
                &vote,
                HistoryRequest::Bound(&epoch),
                end(),
                |h| {
                    let reply = hooks::drive(h.call()?, &vote)?;
                    assert!(reply.matches_control(&vote.action));
                    Ok(reply.encode()?)
                },
            )
            .unwrap();
        let owed = writer::snapshot(&s.scratch, StoreKind::Main, |tx| {
            Ok(c.read(tx, Slot::RegistrationOwed)?.stored().is_some())
        })
        .unwrap();
        assert_eq!(owed, !accepted);
    }
}

#[test]
fn unchanged_history_still_requires_the_driver_proof_and_advances_the_original_turn() {
    let f = Fixture::new();
    let s = &f.service;
    let hook = prepare("main", Some(open(s, &f.settings)));
    HistoryAccess(s)
        .admit(
            &f.settings,
            &hook,
            HistoryRequest::Prepare(None),
            end(),
            |h| {
                let ctx = h.call()?;
                let (c, pin) = ctx.pins.clone().unwrap();
                let stamp =
                    writer::snapshot(ctx.scratch, StoreKind::Main, |tx| c.turn_stamp(tx)).unwrap();
                assert_eq!(
                    reserve(ctx)?.immediate(ctx, Write::CountHold { holds: 0 }, |_| Ok(false)),
                    Err(Refusal::Conflict)
                );
                assert_eq!(
                    reserve(ctx)?.immediate(ctx, Write::CountHold { holds: 0 }, |_| Ok(true))?,
                    Applied::Done
                );
                assert_eq!(
                    writer::snapshot(ctx.scratch, StoreKind::Main, |tx| Ok(c.turn(tx)?.holds))
                        .unwrap(),
                    1
                );
                assert_eq!(
                    immediate(
                        ctx,
                        Write::ResetPrompt,
                        move |tx| Ok(c.turn(tx)?.holds == 1)
                    )?,
                    Applied::Done
                );
                assert_eq!(ctx.book.current(&pin), Err(receipts::Error::Stale));
                assert_eq!(ctx.pins.as_ref().unwrap().1.turn(), pin.turn() + 1);
                assert!(
                    !writer::snapshot(ctx.scratch, StoreKind::Main, |tx| stamp.current(tx))
                        .unwrap()
                );
                Ok(object! {})
            },
        )
        .unwrap();
}
