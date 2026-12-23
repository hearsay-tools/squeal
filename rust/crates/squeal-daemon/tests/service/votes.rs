use super::*;

fn answer(ctx: &Live<'_>, report: Option<ReportId>, text: &str) -> Reply {
    Reply::Answer {
        generation: Some(ctx.pins.as_ref().unwrap().0.generation().clone()),
        report,
        answer: Answer::Context(text.into()),
    }
}

fn bundle(ctx: &Live<'_>, revision: i64) -> Bundle {
    let (c, _) = ctx.pins.as_ref().unwrap();
    writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
        let mut bundle = Bundle::new(c);
        bundle
            .patches
            .push(c.patch(tx, Change::Revision(revision))?);
        bundle.heard_at_stop(tx, true)
    })
    .unwrap()
}

fn offer(case: &Case, revision: i64) -> ReportId {
    let wait = case.issue();
    let reply = case
        .step(Action::Poll(wait.clone()), |ctx, mut step| {
            let lease = step.claim(ctx)?;
            assert!(matches!(
                case.call(Action::Cancel(wait), end()),
                Err(Refusal::Conflict)
            ));
            lease.offer(ctx, bundle(ctx, revision), |r| answer(ctx, Some(r), "held"))
        })
        .unwrap();
    let Reply::Answer {
        report: Some(id), ..
    } = reply
    else {
        panic!("expected held")
    };
    id
}

#[test]
fn vote_needs_the_current_turn_and_commits_the_exact_accepted_patch_only() {
    let case = Case::new();
    let report = offer(&case, 21);
    case.vote(report.clone(), false).unwrap();
    assert_eq!(case.vote(report, true), Err(Refusal::Conflict));
    assert_ne!(case.revision(), Some(21));
    let report = offer(&case, 22);
    case.step(case.hook.action.clone(), |ctx, _| {
        assert_eq!(immediate(ctx, Write::Prompt, |_| Ok(true))?, Applied::Done);
        Ok(Miss)
    })
    .unwrap();
    assert_eq!(case.vote(report, true), Err(Refusal::Conflict));
    assert_ne!(case.revision(), Some(22));
    let report = offer(&case, 23);
    case.vote(report.clone(), true).unwrap();
    assert_eq!(case.revision(), Some(23));
    assert_eq!(case.vote(report, true), Err(Refusal::Conflict));
}

#[test]
fn departure_requires_the_explicit_flag_a_positive_vote_and_the_committed_pin() {
    let mut case = Case::new();
    case.hook = prepare("child", None);
    let Action::Prepare(p) = &mut case.hook.action else {
        unreachable!()
    };
    p.started_ms = hooks::now().unwrap();
    p.event = Event::SubagentStop {
        active: false,
        fork: false,
    };
    case.f
        .service
        .event(
            &case.f.settings.root,
            &case.id,
            &case.hook,
            end(),
            |ctx, h| {
                in_turn(ctx, h, || {})?;
                Ok(Miss)
            },
        )
        .unwrap();
    let offer_child = |rev, depart| {
        let reply = case
            .step(case.hook.action.clone(), |ctx, mut step| {
                let lease = step.claim(ctx)?;
                let b = bundle(ctx, rev);
                let b = if depart {
                    b.end_child_after_acceptance()
                } else {
                    b
                };
                lease.offer(ctx, b, |r| answer(ctx, Some(r), "child news"))
            })
            .unwrap();
        let Reply::Answer {
            report: Some(id), ..
        } = reply
        else {
            panic!("expected held")
        };
        id
    };
    case.vote(offer_child(41, false), true).unwrap();
    assert_eq!(case.revision(), Some(41)); // child alone does not imply departure
    case.vote(offer_child(42, true), false).unwrap();
    assert_eq!(case.revision(), Some(41));
    // Force the vote to rotate before removal. Revoking on the pre-vote
    // pin would fail the owner's lifecycle compare and strand the child.
    case.step(case.hook.action.clone(), |ctx, _| {
        let end = Write::End {
            idle: stop::Idle::default(),
            at_revision: None,
        };
        assert_eq!(immediate(ctx, end, |_| Ok(true))?, Applied::Done);
        Ok(Miss)
    })
    .unwrap();
    let r = offer_child(43, true);
    assert_eq!(case.revision(), Some(41));
    case.vote(r, true).unwrap();
    case.step(case.hook.action.clone(), |ctx, _| {
        assert!(ctx.pins.is_none());
        Ok(Miss)
    })
    .unwrap();
}

#[test]
fn a_lost_writer_ticket_quarantines_even_after_the_job_commits() {
    let case = Case::new();
    let report = offer(&case, 55);
    let release = case.f.stall();
    let vote = Action::Verdict {
        report,
        accepted: true,
    };
    let main = &case.f.service.writers[0];
    let before = main.stats().submitted;
    let result = case.call(vote.clone(), Instant::now() + Duration::from_millis(250));
    assert!(matches!(result, Err(Refusal::Unavailable)));
    assert!(main.stats().submitted > before);
    assert_ne!(case.revision(), Some(55));
    release.send(()).unwrap();
    wait(|| case.revision() == Some(55));
    assert!(matches!(
        recovery::preflight(&case, end()),
        Err(Refusal::Busy)
    ));
    assert!(matches!(case.call(vote, end()), Err(Refusal::Busy)));
    case.step(case.hook.action.clone(), |ctx, _| {
        assert!(matches!(reserve(ctx), Err(Refusal::Busy)));
        assert_eq!(
            immediate(ctx, Write::Prompt, |_| Ok(true)),
            Err(Refusal::Busy)
        );
        Ok(Miss)
    })
    .unwrap();
}

#[test]
fn reply_envelope_is_charged_before_transfer_and_silent_effects_are_guarded() {
    let case = Case::new();
    let text = "a".repeat(squeal_hooks::MAX_REPLY_BYTES - 10);
    case.step(case.hook.action.clone(), |ctx, _| {
        let lease = reserve(ctx)?;
        let result = lease.offer(ctx, bundle(ctx, 60), |r| answer(ctx, Some(r), &text));
        assert!(matches!(result, Err(Refusal::TooLarge)));
        let quiet = |ctx: &Live<'_>| {
            let mut b = bundle(ctx, 61);
            b.contact = settlement::Contact::Seen;
            b
        };
        let reply = answer(ctx, None, &text);
        let b = quiet(ctx);
        let result = reserve(ctx)?.silent(ctx, b, |_| panic!("submitted oversized reply"), reply);
        assert!(matches!(result, Err(Refusal::TooLarge)));
        assert_ne!(case.revision(), Some(61));
        let reply = Reply::Answer {
            generation: Some(ctx.pins.as_ref().unwrap().0.generation().clone()),
            report: None,
            answer: Answer::Silent,
        };
        let b = quiet(ctx);
        assert!(matches!(
            reserve(ctx)?.silent(ctx, b, |_| Ok(false), reply.clone()),
            Err(Refusal::Conflict)
        ));
        assert_ne!(case.revision(), Some(61));
        let b = quiet(ctx);
        reserve(ctx)?.silent(ctx, b, |_| Ok(true), reply)
    })
    .unwrap();
    assert_eq!(case.revision(), Some(61));
}

#[test]
fn only_guarded_end_revision_movement_returns_moved() {
    let case = Case::new();
    case.step(case.hook.action.clone(), |ctx, _| {
        let end = Write::End {
            idle: stop::Idle {
                revision: Some(999),
                ..Default::default()
            },
            at_revision: Some(999),
        };
        assert_eq!(
            reserve(ctx)?.immediate(ctx, end, |_| Ok(true))?,
            Applied::Moved
        );
        assert_eq!(
            reserve(ctx)?.immediate(ctx, Write::Prompt, |_| Ok(false)),
            Err(Refusal::Conflict)
        );
        assert_eq!(ctx.pins.as_ref().unwrap().1.turn(), 0);
        assert_eq!(
            reserve(ctx)?.immediate(ctx, Write::Prompt, |_| Ok(true))?,
            Applied::Done
        );
        assert_eq!(ctx.pins.as_ref().unwrap().1.turn(), 1);
        Ok(Miss)
    })
    .unwrap();
}

#[path = "recovery.rs"]
mod recovery;
