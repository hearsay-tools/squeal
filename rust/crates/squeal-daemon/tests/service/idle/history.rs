use super::*;
use crate::service::{
    HistoryAccess, HistoryRequest,
    hooks::{Continuation, Live},
};
use squeal_hooks::stop::{Idle, Saved};
use std::ops::ControlFlow::{Break, Continue};

#[test]
fn peer_delay_does_not_park_or_reserve_a_receipt() {
    let f = Fixture::new();
    let generation = open(&f.service, &f.settings);
    let mut hook = prepare("main", Some(generation));
    let Action::Prepare(p) = &mut hook.action else {
        unreachable!()
    };
    p.started_ms = hooks::now().unwrap() - 11_000;
    p.event = Event::Wait { timeout_ms: 60_000 };
    let news_by = Instant::now() + Duration::from_secs(49);
    for _ in 0..2 {
        HistoryAccess(&f.service)
            .admit(
                &f.settings,
                &hook,
                HistoryRequest::Prepare(None),
                end(),
                |h| {
                    let ctx = h.call()?;
                    let delay = ctx.history_idle(&hook, news_by, || panic!())?;
                    assert!(matches!(delay, Continue(ms) if ms == Duration::from_millis(250)));
                    hooks::drive::reserve(ctx)?.abandon();
                    let pin = &ctx.pins.as_ref().unwrap().1;
                    let id = ctx
                        .book
                        .wait(pin, receipts::WaitKind::Idle, end(), None)
                        .unwrap();
                    ctx.book.cancel(pin, &id).unwrap();
                    Ok(object! {})
                },
            )
            .unwrap();
    }
}

const X: &str = "app\0x";
const RED: &str = "UPDATE main.known_states SET outcome='fail',validity='pending',fingerprint='A',summary='broken',observed_at=1,origin_kind='own' WHERE check_id=1";

fn at_k() -> Idle {
    Idle {
        owed: [(X.into(), Saved::Key(Some("K".into())))].into(),
        revision: Some(1),
        ..Default::default()
    }
}

fn write<T: Send + 'static>(
    f: &Fixture,
    job: impl Fn(&rusqlite::Transaction<'_>) -> rusqlite::Result<T> + Send + 'static,
) -> T {
    let mut ticket = f.service.writers[0]
        .submit(Job::new("history", Priority::Edit, job))
        .unwrap();
    let mut result = None;
    wait(|| {
        result = ticket.poll();
        result.is_some()
    });
    match result.unwrap() {
        writer::Completion::Committed(v) => v,
        writer::Completion::RolledBack { error, .. } | writer::Completion::Ambiguous(error) => {
            panic!("{error}")
        }
    }
}

fn sql(f: &Fixture, sql: &str) {
    let id = squeal_store::layout::worktree_id_of_real_path(f.settings.root.to_str().unwrap());
    let sql = sql.replace("@wt", &id);
    write(f, move |tx| {
        tx.execute_batch(&sql)?;
        crate::prove::prove(tx, &id)
    });
}

fn seed(f: &Fixture, harness: Harness, idle: Option<Idle>) -> Session<'_> {
    let root = f.settings.root.to_str().unwrap().to_owned();
    write(f, move |tx| {
        crate::ledger::register(tx, &root, &format!("{root}/.git"), true, 1)
    });
    sql(f, "INSERT INTO revisions VALUES('@wt',1,1,NULL,0,'watch','[]');
        INSERT INTO main.test_file_keys VALUES('@wt','app','x','K',1,'queued');
        INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES(1,'test','app','x','case',0,1);
        INSERT INTO main.known_states(worktree_id,check_id,outcome,validity) VALUES('@wt',1,'pass','current');");
    let mut hook = prepare("main", None);
    hook.harness = harness;
    let Action::Prepare(p) = &mut hook.action else {
        unreachable!()
    };
    p.event = Event::Stop {
        active: false,
        guarded: false,
    };
    let mut generation = None;
    peer(f, &hook, None, |ctx| {
        let inputs = Inputs {
            scratch: ctx.scratch,
            env: ctx.env,
            presence: ctx.presence()?,
        };
        let opened = hook_registration::open(
            ctx.owner,
            &mut ctx.fence,
            Open::AtStop(&ctx.key),
            harness,
            None,
            2,
            inputs,
            ctx.deadline,
        )?
        .unwrap();
        generation = Some(opened.consumer.generation().clone());
        ctx.adopt(opened.consumer)?;
        if let Some(mut idle) = idle {
            use hooks::drive::{Applied, immediate};
            use settlement::Action as Write;
            assert_eq!(
                immediate(ctx, Write::CountHold { holds: 0 }, |_| Ok(true))?,
                Applied::Done
            );
            idle.handoff_ms = Some(2);
            assert_eq!(
                immediate(
                    ctx,
                    Write::End {
                        idle,
                        at_revision: Some(1)
                    },
                    |_| Ok(true)
                )?,
                Applied::Done
            );
        }
        Ok(())
    })
    .unwrap();
    Session {
        f,
        registration: String::new(),
        who: Hook {
            harness,
            session: "s".into(),
            agent: "main".into(),
            action: generation.unwrap(),
        },
    }
}

fn peer(
    f: &Fixture,
    hook: &Hook,
    stamp: Option<&consumers::TurnStamp>,
    run: impl FnOnce(&mut Live<'_>) -> Result<(), Refusal>,
) -> Result<(), Refusal> {
    HistoryAccess(&f.service)
        .admit(
            &f.settings,
            hook,
            HistoryRequest::Prepare(stamp),
            end(),
            |h| {
                run(h.call()?)?;
                Ok(object! {})
            },
        )
        .map(|_| ())
}

#[test]
fn historical_ends_keep_pending_and_untold_but_not_a_handoff() {
    for (harness, event) in [
        (Harness::Codex, Event::Interrupt),
        (
            Harness::Antigravity,
            Event::Stop {
                active: true,
                guarded: true,
            },
        ),
    ] {
        let f = Fixture::new();
        let s = seed(&f, harness, None);
        sql(&f, "INSERT INTO meta VALUES('refined.@wt','0');
            INSERT INTO main.test_file_keys VALUES('@wt','app','y',NULL,1,NULL);
            INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES(2,'test','app','y','untold',0,2);
            INSERT INTO main.known_states(worktree_id,check_id,outcome,validity,observed_at) VALUES('@wt',2,'fail','stale',1)");
        let hook = s.hook(s.action(event, 0));
        peer(&f, &hook, None, |ctx| {
            assert!(matches!(
                hooks::drive(ctx, &hook)?,
                Reply::Answer {
                    report: None,
                    answer: Answer::Silent,
                    ..
                }
            ));
            Ok(())
        })
        .unwrap();
        let mut expected = at_k();
        expected.new_test_files = true;
        expected.owed.insert("app\0y".into(), Saved::Key(None));
        assert_eq!(s.idle(), Some(expected));
    }
}

#[test]
fn private_delay_then_lost_rejected_and_accepted_wake_use_distinct_owners() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let mut f = Fixture::new();
    let s = seed(&f, Harness::ClaudeCode, Some(at_k()));
    let hook = s.hook(s.wait());
    let news_by = Instant::now() + Duration::from_secs(49);
    let (c, stamp) = s.read(|tx, c| Ok((c.clone(), c.turn_stamp(tx)?)));
    let scratch = f.service.scratch.clone();
    let settings = f.settings.clone();
    let id = c.key().identity().worktree_id.clone();
    let _dir = std::mem::replace(&mut f._tmp, tempfile::tempdir().unwrap());
    drop(f);
    let open = || receipts::Private::<Continuation>::open(&scratch, &settings.root, end()).unwrap();
    let mut private = open();
    private
        .with_call(&settings, &hook, Some(&stamp), |ctx| {
            assert!(matches!(
                ctx.history_idle(&hook, news_by, || panic!())?,
                Continue(_)
            ));
            Ok(())
        })
        .unwrap();
    private.close().unwrap();
    {
        let _owner = ServerGuard::acquire(&scratch).unwrap();
        let writers = Writers::open(&scratch).unwrap();
        let mut ticket = writers
            .writer(StoreKind::Main)
            .submit(Job::new("fail", Priority::Edit, move |tx| {
                tx.execute(RED, [])?;
                crate::prove::prove(tx, &id)
            }))
            .unwrap();
        wait(|| match ticket.poll() {
            Some(writer::Completion::Committed(())) => true,
            None => false,
            _ => panic!(),
        });
        writers.close().unwrap();
    }
    for vote in [None, Some(false), Some(true)] {
        let mut private = open();
        let (pin, id) = private
            .with_call(&settings, &hook, Some(&stamp), |ctx| {
                let Break(Reply::Answer {
                    report: Some(id),
                    answer: Answer::Wake(text),
                    ..
                }) = ctx.history_idle(&hook, news_by, || true)?
                else {
                    panic!("wake expected")
                };
                assert!(text.as_str().unwrap().contains("PASS -> FAIL"));
                Ok((ctx.pins.as_ref().unwrap().1.clone(), id))
            })
            .unwrap();
        let suspended = private.suspend(pin, id.clone()).unwrap();
        if let Some(accept) = vote {
            let receipt = suspended
                .verdict(
                    &id,
                    accept,
                    hooks::now().unwrap(),
                    end(),
                    |_, _, _, _| unreachable!(),
                )
                .unwrap();
            assert_eq!(receipt.is_some(), accept);
        } else {
            drop(suspended);
        }
        writer::snapshot(&scratch, StoreKind::Main, |tx| {
            let accepted = vote == Some(true);
            assert_eq!(c.turn(tx)?.idle.is_none(), accepted);
            assert_eq!(c.turn(tx)?.holds, 1);
            assert_eq!(
                c.view(tx)?.told(1).unwrap().fingerprint.as_deref(),
                accepted.then_some("A")
            );
            assert_eq!(stamp.current(tx)?, !accepted);
            Ok(())
        })
        .unwrap();
    }
}

#[path = "races.rs"]
mod races;

#[path = "selection.rs"]
mod selection;

#[path = "peer.rs"]
mod peer;

#[path = "private_wait.rs"]
mod private_wait;
