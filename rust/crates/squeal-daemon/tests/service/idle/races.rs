use super::*;
use hooks::drive::{Applied, immediate};
use settlement::Action as Write;

#[test]
fn a_rekey_during_claim_must_trim_before_sleep_even_if_k_returns() {
    let f = Fixture::new();
    let s = seed(&f, Harness::ClaudeCode, Some(at_k()));
    let stamp = s.read(|tx, c| c.turn_stamp(tx));
    let hook = s.hook(s.wait());
    sql(&f, RED);
    let before = s.contact();
    peer(&f, &hook, Some(&stamp), |ctx| {
        let decision = ctx.history_idle(&hook, end(), || {
            sql(&f, "UPDATE main.test_file_keys SET key='L'");
            true
        })?;
        assert!(matches!(decision, Continue(_)));
        hooks::drive::reserve(ctx)?.abandon();
        Ok(())
    })
    .unwrap();
    let after = s.idle().unwrap();
    assert!(after.owed.is_empty());
    assert_eq!(after.handoff_ms, Some(2));
    sql(&f, "UPDATE main.test_file_keys SET key='K'");
    peer(&f, &hook, Some(&stamp), |ctx| {
        assert!(matches!(
            ctx.history_idle(&hook, end(), || panic!())?,
            Continue(_)
        ));
        Ok(())
    })
    .unwrap();
    assert_eq!(before, s.contact());
}

#[test]
fn cancellation_and_movement_do_not_commit_tentative_trims() {
    let f = Fixture::new();
    let s = seed(&f, Harness::ClaudeCode, Some(at_k()));
    let hook = s.hook(s.wait());
    let before = s.idle();
    let contact = s.contact();
    sql(&f, "UPDATE main.test_file_keys SET key='L'");
    for cancel in [true, false] {
        let result = peer(&f, &hook, None, |ctx| {
            let _ = ctx.history_idle(&hook, end(), || {
                if !cancel {
                    sql(&f, "UPDATE main.test_file_keys SET key='K'");
                }
                !cancel
            })?;
            panic!("lost trim")
        });
        assert_eq!(result, Err(Refusal::Conflict));
        assert_eq!(before, s.idle());
    }
    sql(&f, "DELETE FROM main.test_file_keys");
    peer(&f, &hook, None, |ctx| {
        assert!(matches!(
            ctx.history_idle(&hook, end(), || true)?,
            Continue(_)
        ));
        Ok(())
    })
    .unwrap();
    assert!(s.idle().unwrap().owed.is_empty());
    assert_eq!(contact, s.contact());
}

#[test]
fn timeout_never_claims_red_and_respects_both_original_bounds_and_cancellation() {
    let f = Fixture::new();
    let s = seed(&f, Harness::ClaudeCode, Some(at_k()));
    sql(&f, RED);
    let hook = s.hook(s.wait());
    let before = s.contact();
    let idle = s.idle();
    let too_old = s.hook(s.action(Event::Wait { timeout_ms: 10_000 }, 12_001));
    for (request, by) in [
        (&too_old, end()),
        (&hook, Instant::now() - Duration::from_secs(3)),
    ] {
        let result = peer(&f, request, None, |ctx| {
            let _ = ctx.history_idle(request, by, || panic!("expired"))?;
            panic!("expired")
        });
        assert_eq!(result, Err(Refusal::Unavailable));
    }
    let by = Instant::now();
    assert_eq!(
        peer(&f, &hook, None, |ctx| {
            let _ = ctx.history_idle(&hook, by, || false)?;
            panic!()
        }),
        Err(Refusal::Conflict)
    );
    assert_eq!(before, s.contact());
    peer(&f, &hook, None, |ctx| {
        assert!(matches!(
            ctx.history_idle(&hook, by, || true)?,
            Break(Reply::Answer {
                report: None,
                answer: Answer::Silent,
                ..
            })
        ));
        Ok(())
    })
    .unwrap();
    let after = s.contact();
    assert!(after.0 > before.0 && after.1 == before.1);
    assert_eq!(s.idle(), idle);
}

#[test]
fn superseding_prompt_beats_a_held_vote_and_the_old_stamp_cannot_readmit() {
    let f = Fixture::new();
    let s = seed(&f, Harness::ClaudeCode, Some(at_k()));
    let stamp = s.read(|tx, c| c.turn_stamp(tx));
    sql(&f, RED);
    let hook = s.hook(s.wait());
    let before = s.contact();
    peer(&f, &hook, Some(&stamp), |ctx| {
        let Break(Reply::Answer {
            report: Some(report),
            ..
        }) = ctx.history_idle(&hook, end(), || true)?
        else {
            panic!()
        };
        assert_eq!(immediate(ctx, Write::Prompt, |_| Ok(true))?, Applied::Done);
        let vote = s.hook(Action::Verdict {
            report,
            accepted: true,
        });
        assert!(matches!(hooks::drive(ctx, &vote), Err(Refusal::Conflict)));
        Ok(())
    })
    .unwrap();
    assert_eq!(
        peer(&f, &hook, Some(&stamp), |_| panic!()),
        Err(Refusal::Conflict)
    );
    assert!(s.idle().is_none());
    peer(&f, &hook, None, |ctx| {
        assert!(matches!(
            ctx.history_idle(&hook, end(), || panic!())?,
            Continue(_)
        ));
        Ok(())
    })
    .unwrap();
    assert_eq!(s.contact(), before);
}

#[test]
fn peer_pays_only_the_first_observation_through_the_saved_refinement_cut() {
    let f = Fixture::new();
    let idle = Idle {
        new_test_files: true,
        revision: Some(1),
        ..Default::default()
    };
    let s = seed(&f, Harness::ClaudeCode, Some(idle));
    let hook = s.hook(s.wait());
    sql(&f, RED);
    sql(&f, "INSERT INTO revisions VALUES('@wt',2,2,NULL,0,'watch','[]');
        INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES
        (2,'test','app','y','inside',0,2),(3,'test','app','z','outside',0,2);
        INSERT INTO main.known_states(worktree_id,check_id,outcome,validity,observed_at,fingerprint) VALUES
        ('@wt',2,'fail','current',1,'Y'),('@wt',3,'fail','current',2,'Z')");
    let mut vote = None;
    let access = HistoryAccess(&f.service);
    access
        .admit(
            &f.settings,
            &hook,
            HistoryRequest::Prepare(None),
            end(),
            |h| {
                let Break(reply) = h.call()?.history_idle(&hook, end(), || true)? else {
                    panic!()
                };
                let Reply::Answer {
                    report: Some(report),
                    answer: Answer::Wake(text),
                    ..
                } = &reply
                else {
                    panic!()
                };
                let text = text.as_str().unwrap();
                assert!(text.contains("inside") && text.contains("stale"));
                assert!(!text.contains("outside") && !text.contains("PASS -> FAIL"));
                vote = Some((
                    h.epoch().to_owned(),
                    s.hook(Action::Verdict {
                        report: report.clone(),
                        accepted: true,
                    }),
                ));
                Ok(reply.encode()?)
            },
        )
        .unwrap();
    let (epoch, vote) = vote.unwrap();
    access
        .admit(
            &f.settings,
            &vote,
            HistoryRequest::Bound(&epoch),
            end(),
            |h| Ok(hooks::drive(h.call()?, &vote)?.encode()?),
        )
        .unwrap();
    s.read(|tx, c| {
        let view = c.view(tx)?;
        assert!(view.told(1).unwrap().fingerprint.is_none());
        assert_eq!(view.told(2).unwrap().fingerprint.as_deref(), Some("Y"));
        assert!(view.told(3).is_none());
        Ok(())
    });
}

#[test]
fn a_queued_timeout_cannot_touch_after_the_extra_two_seconds() {
    // Stall the Main writer after COMMIT, never in a transaction.
    struct Pause(mpsc::Receiver<()>);
    impl Drop for Pause {
        fn drop(&mut self) {
            self.0.recv_timeout(Duration::from_secs(5)).unwrap();
        }
    }
    let f = Fixture::new();
    let s = seed(&f, Harness::ClaudeCode, None);
    let hook = s.hook(s.wait());
    let before = s.contact();
    let (release, rx) = mpsc::sync_channel(1);
    let pause = Pause(rx);
    let result = peer(&f, &hook, None, |ctx| {
        let pin = ctx.pins.as_ref().unwrap().1.clone();
        let _stall = ctx
            .book
            .synchronize(&pin, end(), move |_| {
                let _keep = &pause;
                Ok(())
            })
            .unwrap();
        let by = Instant::now() - Duration::from_millis(1500);
        let result = ctx.history_idle(&hook, by, || true);
        release.send(()).unwrap();
        ctx.book.drain().unwrap();
        // Withdrawn, so it cannot land later and does not mute the session.
        assert_eq!(ctx.book.quiescent(&pin), Ok(()));
        result.map(|_| ())
    });
    assert_eq!(result, Err(Refusal::Unavailable));
    assert_eq!(before, s.contact());
}

#[test]
fn saved_null_needs_inventory_while_legacy_owed_files_do_not() {
    let missing = "DELETE FROM main.test_file_keys";
    for (saved, inventory, wakes) in [
        (Saved::Key(None), missing, false),
        (
            Saved::Key(None),
            "UPDATE main.test_file_keys SET key=NULL",
            true,
        ),
        (Saved::Legacy, missing, true),
    ] {
        let f = Fixture::new();
        let mut idle = at_k();
        idle.owed.insert(X.into(), saved);
        let s = seed(&f, Harness::ClaudeCode, Some(idle));
        sql(&f, RED);
        sql(&f, inventory);
        let hook = s.hook(s.wait());
        peer(&f, &hook, None, |ctx| {
            match ctx.history_idle(&hook, end(), || true)? {
                Break(Reply::Answer {
                    report: Some(_),
                    answer: Answer::Wake(_),
                    ..
                }) => assert!(wakes),
                Continue(_) => assert!(!wakes),
                _ => panic!(),
            }
            Ok(())
        })
        .unwrap();
        assert_eq!(s.idle().unwrap().owed.contains_key(&X.into()), wakes);
    }
}
