use super::*;
use crate::consumers::LeaveStamp;
use hooks::drive::{Step, committed};

fn real() -> Hook {
    stop(
        "child",
        Event::SubagentStop {
            active: true,
            fork: false,
        },
    )
}

fn vote(report: ReportId) -> Hook {
    let mut h = real();
    h.action = Action::Verdict {
        report,
        accepted: true,
    };
    h
}

fn held(reply: Reply) -> ReportId {
    let Reply::Answer {
        report: Some(id),
        answer: Answer::Context(_),
        ..
    } = reply
    else {
        panic!("expected a held child report");
    };
    id
}

impl Case {
    fn prelude(&self, at: i64) -> LeaveStamp {
        let mut mark = None;
        self.f
            .service
            .event(&self.f.settings.root, &self.id, &real(), end(), |ctx, _| {
                let (c, p) = ctx.pins.as_ref().unwrap();
                let (p, stamp) = ctx
                    .book
                    .mark_leaving(p, c, at, end(), |_| Ok(true))
                    .unwrap();
                ctx.advance(p)?;
                mark = Some(stamp);
                Ok(Miss)
            })
            .unwrap();
        mark.unwrap()
    }

    fn admit(&self, stamp: LeaveStamp) -> Result<Reply, Refusal> {
        let value =
            self.f
                .service
                .event(&self.f.settings.root, &self.id, &real(), end(), |ctx, h| {
                    let step = Step::take(ctx, h)?;
                    ctx.fast_after_leave(step, stamp)
                })?;
        Ok(Reply::decode(&value).unwrap())
    }

    fn mark_is(&self, stamp: LeaveStamp) -> bool {
        let wt =
            squeal_store::layout::worktree_id_of_real_path(self.f.settings.root.to_str().unwrap());
        writer::snapshot(&self.f.service.scratch, StoreKind::Main, |tx| {
            let c = Key::new(&wt, "s", "child")?.resolve(tx)?.unwrap();
            stamp.current(tx, &c)
        })
        .unwrap()
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn stale_prelude_cannot_retarget_silent_contact_or_departure() {
    let c = Case::new(Harness::ClaudeCode, REQUIRED, RED);
    c.open("child");
    let at = hooks::now().unwrap();
    let old = c.prelude(at);
    let next = c.prelude(at);
    assert!(matches!(c.admit(old), Err(Refusal::Conflict)));
    assert!(c.mark_is(next));
    assert!(c.turn("child").unwrap().0.idle.is_some());
    assert!(matches!(
        c.admit(next),
        Ok(Reply::Answer {
            answer: Answer::Silent,
            report: None,
            ..
        })
    ));
    assert!(c.turn("child").is_none());
}

#[test]
#[ignore = "requires paired Node executables"]
fn busy_preparation_and_veto_never_reacquire_or_remove_the_mark() {
    let c = Case::new(Harness::ClaudeCode, REQUIRED, RED);
    c.editor("child");
    c.fail();
    let mark = c.prelude(hooks::now().unwrap());
    let report = held(c.admit(mark).unwrap());
    assert!(c.mark_is(mark));
    assert!(matches!(c.admit(mark), Err(Refusal::Busy)));
    assert!(c.mark_is(mark));
    c.vote("child", report, false);
    assert!(c.mark_is(mark));
    let report = held(c.child(true, false));
    assert!(!c.mark_is(mark));
    c.vote("child", report, true);
    assert!(c.turn("child").is_none());
}

#[test]
#[ignore = "requires paired Node executables"]
fn same_ms_remark_vetoes_block_clear_without_paying_for_news() {
    let config = format!(r#"{REQUIRED},"stop":{{"requireFullSuite":true}}"#);
    let c = Case::new(Harness::ClaudeCode, &config, RED);
    c.editor("child");
    c.fail();
    let (_, report) = policy::block(c.child(false, false));
    let replacement = c.prelude(c.turn("child").unwrap().1.unwrap());
    assert_eq!(c.refused(vote(report.unwrap())), Refusal::Conflict);
    assert!(c.mark_is(replacement));
    let (text, report) = policy::block(c.child(false, false));
    assert!(text.contains("red"));
    c.vote("child", report.unwrap(), true);
    assert!(c.turn("child").unwrap().1.is_none());
}

#[test]
#[ignore = "requires paired Node executables"]
fn changed_child_after_positive_vote_survives_final_removal() {
    for race in ["resume", "remark", "replace"] {
        let c = Case::new(Harness::ClaudeCode, REQUIRED, RED);
        c.editor("child");
        c.fail();
        let report = held(c.child(true, false));
        let at = c.turn("child").unwrap().1.unwrap();
        let mut next = None;
        let result = c.f.service.event(
            &c.f.settings.root,
            &c.id,
            &vote(report.clone()),
            end(),
            |ctx, _| {
                let p = &ctx.pins.as_ref().unwrap().1;
                let settled = ctx
                    .book
                    .verdict(p, &report, true, hooks::now()?, end())
                    .unwrap()
                    .unwrap();
                assert!(settled.end_child && settled.leave.is_some());
                assert_ne!(p.turn(), settled.pin.turn());
                match race {
                    "resume" => c.act("child", settlement::Action::Resume),
                    "remark" => next = Some(c.prelude(at)),
                    _ => {
                        assert!(c.open("child") != p.identity().action);
                    }
                }
                committed(ctx, settled)?;
                Ok(Miss)
            },
        );
        assert_eq!(result, Err(Refusal::Conflict));
        let (turn, mark) = c.turn("child").unwrap();
        assert_eq!(turn.idle.is_some(), race == "replace");
        assert_eq!(mark, next.map(|stamp| stamp.at()));
        if let Some(stamp) = next {
            assert!(c.mark_is(stamp));
        }
    }
}
