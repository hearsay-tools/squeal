//! Live slow driver tests.
use super::*;
use squeal_hooks::{Answer, Reply};

fn call(f: &Fixture, id: &str, hook: Hook) -> Result<Reply, Refusal> {
    let v = f.service.dispatch(
        Request::Hook {
            root: f.settings.root.clone(),
            registration: id.into(),
            hook,
        },
        end(),
    )?;
    Ok(Reply::decode(&v).unwrap())
}

fn slow(g: Generation) -> Hook {
    let mut h = prepare("main", Some(g));
    let Action::Prepare(p) = &mut h.action else {
        unreachable!()
    };
    p.started_ms = hooks::now().unwrap();
    p.event = Event::StopSlow { guarded: false };
    h
}

#[test]
fn no_required_group_is_explicit_silence_not_a_miss() {
    let f = Fixture::new();
    let g = open(&f.service, &f.settings);
    let id = f.register();
    assert!(matches!(
        call(&f, &id, slow(g)).unwrap(),
        Reply::Answer {
            report: None,
            answer: Answer::Silent,
            ..
        }
    ));
}

use crate::{
    consumers::{Slot, Turn},
    service::hooks::drive::{Applied, immediate},
};
use settlement::Action as Write;
use squeal_hooks::{ReportId, WaitId, stop::Idle};

struct Case {
    f: Fixture,
    id: String,
    g: Generation,
    harness: Harness,
}

impl Case {
    fn new(f: Fixture, harness: Harness) -> Self {
        let hook = Hook {
            harness,
            session: "s".into(),
            agent: "main".into(),
            action: Lifecycle::Open {
                process: None,
                origin: Origin::Start {
                    source: Some("startup".into()),
                },
            },
        };
        let v = f
            .service
            .dispatch(
                Request::HookOpen {
                    settings: f.settings.clone(),
                    hook,
                },
                end(),
            )
            .unwrap();
        let LifecycleReply::Opened(g) = LifecycleReply::decode(&v).unwrap() else {
            panic!("expected registration")
        };
        let id = f.register();
        Self { f, id, g, harness }
    }
    fn hook(&self) -> Hook {
        Hook {
            harness: self.harness,
            ..slow(self.g.clone())
        }
    }
    fn send(&self, action: Action) -> Result<Reply, Refusal> {
        call(
            &self.f,
            &self.id,
            Hook {
                action,
                ..self.hook()
            },
        )
    }
    #[track_caller]
    fn start(&self) -> Reply {
        self.send(self.hook().action).unwrap()
    }
    fn event(&self, op: impl FnOnce(&mut hooks::Live<'_>)) {
        self.f
            .service
            .event(
                &self.f.settings.root,
                &self.id,
                &self.hook(),
                end(),
                |ctx, _| {
                    op(ctx);
                    Ok(Miss)
                },
            )
            .unwrap();
    }
    fn write(&self, action: Write) {
        self.event(|ctx| assert_eq!(immediate(ctx, action, |_| Ok(true)).unwrap(), Applied::Done));
    }
    fn handoff(&self, stamp: i64) {
        self.write(Write::End {
            idle: Idle {
                handoff_ms: Some(stamp as u64),
                ..Idle::default()
            },
            at_revision: None,
        });
    }
    fn state(&self) -> (Turn, bool, u64) {
        let mut state = None;
        self.event(|ctx| {
            let (c, p) = ctx.pins.as_ref().unwrap();
            state = Some(
                writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
                    Ok((
                        c.turn(tx)?,
                        c.read(tx, Slot::StopWait)?.waits(self.harness),
                        p.turn(),
                    ))
                })
                .unwrap(),
            );
        });
        state.unwrap()
    }
    fn vote(&self, report: ReportId, accepted: bool) {
        assert!(
            matches!(self.send(Action::Verdict {report, accepted}).unwrap(), Reply::Verdict {accepted: a, ..} if a == accepted)
        );
    }
}

fn pending(reply: Reply) -> WaitId {
    let Reply::Pending { wait, .. } = reply else {
        panic!("expected pending")
    };
    wait
}
fn silent(reply: Reply) {
    assert!(matches!(
        reply,
        Reply::Answer {
            report: None,
            answer: Answer::Silent,
            ..
        }
    ));
}
fn required(harness: Harness) -> Case {
    let f = Fixture::new();
    fs::write(
        f.settings.root.join("squeal.config.json"),
        r#"{"stop":{"requireSlowSuite":true}}"#,
    )
    .unwrap();
    Case::new(f, harness)
}

#[test]
fn guarded_skips_and_sequential_antigravity_records_even_at_max_holds() {
    let c = required(Harness::Antigravity);
    c.write(Write::CountHold { holds: 0 });
    let Action::Prepare(mut p) = c.hook().action else {
        unreachable!()
    };
    p.event = Event::StopSlow { guarded: true };
    silent(c.send(Action::Prepare(p)).unwrap());
    assert!(!c.state().1);
    silent(c.start());
    assert!(c.state().1);
    assert_eq!(c.state().0.holds, 1);
}

#[test]
fn record_before_handoff_and_same_ms_prompt_rejects_old_poll() {
    let c = required(Harness::Codex);
    let first = pending(c.start());
    let (_, recorded, epoch) = c.state();
    assert!(recorded);
    let stamp = hooks::now().unwrap();
    c.handoff(stamp);
    c.write(Write::Prompt);
    c.handoff(stamp);
    assert!(matches!(
        c.send(Action::Poll(first)),
        Err(Refusal::Conflict)
    ));
    let (turn, _, next) = c.state();
    assert!(next > epoch);
    assert_eq!(turn.holds, 0);
    assert_eq!(turn.idle.unwrap().handoff_at, Some(stamp));
}

#[test]
fn expired_handoff_budget_does_not_restart_on_dispatch() {
    let c = required(Harness::ClaudeCode);
    let Action::Prepare(mut p) = c.hook().action else {
        unreachable!()
    };
    p.started_ms -= 3100;
    silent(c.send(Action::Prepare(p)).unwrap());
    assert!(c.state().1);
}

#[path = "slow/live.rs"]
mod live;

fn wake(c: &Case, accepted: bool) {
    let mut report = None;
    c.event(|ctx| {
        let (consumer, pin) = ctx.pins.as_ref().unwrap();
        let lease = ctx.book.reserve(pin, end()).unwrap();
        let bundle = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
            settlement::Bundle::new(consumer).wake(tx)
        })
        .unwrap();
        report = Some(ctx.book.offer(lease, bundle).unwrap());
    });
    c.vote(report.unwrap(), accepted);
}

#[test]
fn accepted_wake_cancels_the_wait_even_if_the_stamp_is_reused() {
    let c = required(Harness::ClaudeCode);
    let old = pending(c.start());
    let (turn, recorded, epoch) = c.state();
    assert!(turn.idle.is_some() && recorded);
    let stamp = hooks::now().unwrap();
    c.handoff(stamp);
    wake(&c, true);
    assert!(c.state().0.idle.is_none());
    c.handoff(stamp);
    let (turn, recorded, next) = c.state();
    assert!(recorded && next > epoch && turn.idle.unwrap().handoff_at == Some(stamp));
    assert!(matches!(c.send(Action::Poll(old)), Err(Refusal::Conflict)));
    assert_eq!(c.state().0.holds, 0);
}

#[test]
fn expired_without_handoff_is_terminal_even_if_main_moves() {
    use crate::service::hooks::drive::Step;
    let c = std::rc::Rc::new(required(Harness::ClaudeCode));
    let Action::Prepare(mut p) = c.hook().action else {
        unreachable!()
    };
    p.started_ms -= 3100;
    let case = c.clone();
    Step::before_slow_check(move |s| {
        assert_eq!(s.facts.as_ref().unwrap().view(None).handoff_ms, None);
        case.write(Write::End {
            idle: Idle {
                new_test_files: true,
                ..Idle::default()
            },
            at_revision: None,
        });
        assert_eq!(
            s.recheck().unwrap_err().to_string(),
            "main evidence changed"
        );
    });
    silent(c.send(Action::Prepare(p)).unwrap());
    assert!(c.state().0.idle.unwrap().new_files);
    assert_eq!(Step::slow_calls(), (1, 0));
}
