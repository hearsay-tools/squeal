//! Recorded SQL projection and real settlement, not a Fresh runner or host display.
use super::*;
use squeal_hooks::news::{self, Kind};

fn publish(case: &Case, outcome: &'static str) {
    let root =
        squeal_store::layout::worktree_id_of_real_path(case.f.settings.root.to_str().unwrap());
    let job = Job::new("news", Priority::Edit, move |tx| {
        tx.execute("INSERT OR IGNORE INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
            VALUES(1,'test','app','x','one',0,1)", [])?;
        tx.execute(
            "INSERT INTO main.known_states(worktree_id,check_id,outcome,validity,fingerprint)
            VALUES(?1,1,?2,'stale',CASE WHEN ?2='fail' THEN 'F' END)
            ON CONFLICT(worktree_id,check_id) DO UPDATE SET
            outcome=excluded.outcome,fingerprint=excluded.fingerprint",
            rusqlite::params![root, outcome],
        )?;
        Ok(())
    });
    let ticket = case.f.service.writers[0].submit(job).unwrap();
    assert!(matches!(
        ticket.wait_until(end()),
        writer::Completion::Committed(())
    ));
}

fn prepare_news(case: &Case, expected: Option<Kind>) -> Option<ReportId> {
    let result = case
        .step(batch().action, |ctx, _| {
            let lease = reserve(ctx)?;
            let c = &ctx.pins.as_ref().unwrap().0;
            let (prepared, guard) = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
                let read = crate::test_news::read(tx, c, hooks::now().unwrap(), None)?;
                let roots = news::TempRoots::new(&["/tmp"]);
                let plan = news::plan(&read.snapshot(&roots), None);
                assert!(plan.entries.iter().map(|e| e.kind).eq(expected));
                let patch = plan.patch;
                Ok((read.prepare(patch)?, c.read(tx, Slot::Revision)?.guard()))
            })
            .unwrap();
            let mut b = Bundle::new(c);
            b.patches.push(guard);
            b.tests = Some(settlement::Tests {
                view: prepared.view,
                updates: prepared.updates,
                advance: prepared.advance,
            });
            if expected.is_some() {
                b.contact = settlement::Contact::Delivered;
                lease.offer(ctx, b, |id| answer(ctx, Some(id), "news"))
            } else {
                b.contact = settlement::Contact::Seen;
                lease.ordinary().silent(
                    ctx,
                    b,
                    move |tx| prepared.guard.revalidate(tx),
                    silent(ctx),
                )
            }
        })
        .unwrap();
    match (expected, result) {
        (
            None,
            Reply::Answer {
                report: None,
                answer: Answer::Silent,
                ..
            },
        ) => None,
        (
            Some(_),
            Reply::Answer {
                report: Some(id), ..
            },
        ) => Some(id),
        _ => panic!("wrong receipt"),
    }
}

fn project(case: &Case, expected: Option<Kind>) {
    if let Some(id) = prepare_news(case, expected) {
        case.vote(id.clone(), true).unwrap();
        assert_eq!(case.vote(id, true), Err(Refusal::Conflict));
    }
}

#[test]
fn paid_failure_survives_either_silent_outcome_and_recovery_is_owed_once() {
    for applies in [true, false] {
        let case = active();
        publish(&case, "pass");
        project(&case, None);
        publish(&case, "fail");
        project(&case, Some(Kind::PassToFail));
        lose(&case, applies).send(()).unwrap();
        publish(&case, "pass");
        preflight(&case, end()).unwrap();
        project(&case, Some(Kind::FailToPass));
        project(&case, None);
        publish(&case, "fail");
        project(&case, Some(Kind::PassToFail));
    }
}

#[test]
fn a_lost_positive_vote_cannot_be_recovered_even_when_its_guard_missed() {
    let case = active();
    let (engine, p) = owner(&case);
    publish(&case, "pass");
    project(&case, None);
    publish(&case, "fail");
    let report = prepare_news(&case, Some(Kind::PassToFail)).unwrap();
    case.step(batch().action, |ctx, _| {
        let c = ctx.pins.as_ref().unwrap().0.clone();
        let change = engine
            .book
            .synchronize(&p, end(), move |tx| {
                crate::consumers::apply(tx, &[c.patch(tx, Change::Revision(74))?])
            })
            .unwrap();
        assert!(matches!(
            change.wait_until(end()),
            writer::Completion::Committed(true)
        ));
        Ok(Miss)
    })
    .unwrap();
    let release = case.f.stall();
    let by = Instant::now() + Duration::from_millis(100);
    let vote = case.call(
        Action::Verdict {
            report,
            accepted: true,
        },
        by,
    );
    release.send(()).unwrap();
    assert!(matches!(vote, Err(Refusal::Unavailable)));
    engine.book.drain().unwrap();
    assert_eq!(case.revision(), Some(74));
    // The host may have displayed F but its view is still P. Do not
    // guess payment, nor reopen the receipt to repeat this offer.
    case.step(case.hook.action.clone(), |ctx, _| {
        let c = &ctx.pins.as_ref().unwrap().0;
        let told =
            writer::snapshot(ctx.scratch, StoreKind::Main, |tx| Ok(c.view(tx)?.told(1))).unwrap();
        assert_eq!(
            told.unwrap().outcome,
            squeal_engine::outcomes::Outcome::Pass
        );
        assert!(matches!(reserve(ctx), Err(Refusal::Busy)));
        Ok(Miss)
    })
    .unwrap();
    assert!(matches!(preflight(&case, end()), Err(Refusal::Busy)));
}
