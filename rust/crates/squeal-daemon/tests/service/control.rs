use super::*;
use crate::{
    consumers::{Change, Slot},
    service::hooks::{
        Live,
        drive::{Applied, State, Step, immediate, reserve},
    },
};
use settlement::{Action as Write, Bundle};
use squeal_hooks::{Answer, Process, Reply, ReportId, WaitId, stop};
type Result<T> = std::result::Result<T, Refusal>;

#[test]
fn abandon_during_writer_busy_cannot_release_the_writer_or_a_later_held_report() {
    let f = Fixture::new();
    let s = &f.service;
    open(s, &f.settings);
    let id = f.register();
    s.event(
        &f.settings.root,
        &id,
        &prepare("main", None),
        end(),
        |ctx, _| {
            let (c, p) = ctx.pins.as_ref().unwrap();
            let book = ctx.book;
            let lease = reserve(ctx)?;
            let mut stale = None;
            let release = f.stall();
            thread::scope(|scope| {
                let writing = scope.spawn(|| {
                    book.immediate(p, c, settlement::Action::RecordWait, end(), |_| Ok(true))
                });
                wait(
                    || match book.wait(p, receipts::WaitKind::Idle, end(), None) {
                        Err(receipts::Error::Busy) => true,
                        other => {
                            book.cancel(p, &other.unwrap()).unwrap();
                            false
                        }
                    },
                );
                assert!(matches!(
                    lease.offer(ctx, Bundle::new(c), |id| {
                        stale = Some(id.clone());
                        Reply::Answer {
                            generation: Some(c.generation().clone()),
                            report: Some(id),
                            answer: Answer::Context("busy".into()),
                        }
                    }),
                    Err(Refusal::Busy)
                ));
                assert!(matches!(book.reserve(p, end()), Err(receipts::Error::Busy)));
                release.send(()).unwrap();
                writing.join().unwrap().unwrap();
            });
            let next = book.reserve(p, end()).unwrap();
            book.abandon_preparing(p, &stale.unwrap());
            let report = book.offer(next, settlement::Bundle::new(c)).unwrap();
            book.abandon_preparing(p, &report);
            let (accepted, _) = book.vote(p, &report, true).unwrap().unwrap();
            book.abandon_preparing(p, &report);
            book.release(accepted).unwrap();
            Ok(Miss)
        },
    )
    .unwrap();
}

#[test]
fn private_terminal_grace_is_not_a_longer_public_wait() {
    let f = Fixture::new();
    let s = &f.service;
    open(s, &f.settings);
    let id = f.register();
    s.event(
        &f.settings.root,
        &id,
        &prepare("main", None),
        end(),
        |ctx, _| {
            let (_, pin) = ctx.pins.as_ref().unwrap();
            let by = Instant::now() + Duration::from_secs(3600);
            let book = ctx.book;
            let kind = receipts::WaitKind::Slow;
            let w = book.wait(pin, kind, by, None).unwrap();
            let poll = book.poll(pin, &w).unwrap();
            assert!(poll.deadline() < by - Duration::from_secs(50));
            book.finish(poll).unwrap();
            let w = book.wait_until(pin, kind, by, None).unwrap();
            let poll = book.poll(pin, &w).unwrap();
            assert_eq!(poll.deadline(), by);
            book.finish(poll).unwrap();
            Ok(Miss)
        },
    )
    .unwrap();
}

struct Case {
    f: Fixture,
    id: String,
    hook: Hook,
}
impl Case {
    fn new() -> Self {
        let f = Fixture::new();
        let g = open(&f.service, &f.settings);
        let id = f.register();
        let mut hook = prepare("main", Some(g));
        let Action::Prepare(p) = &mut hook.action else {
            unreachable!()
        };
        p.started_ms = hooks::now().unwrap() - 250;
        p.process = Some(Process::Pid(123));
        p.event = Event::Wait { timeout_ms: 5000 };
        Self { f, id, hook }
    }
    fn call(&self, action: Action, by: Instant) -> Result<Reply> {
        let v = self.f.service.dispatch(
            Request::Hook {
                registration: self.id.clone(),
                root: self.f.settings.root.clone(),
                hook: Hook {
                    action,
                    ..self.hook.clone()
                },
            },
            by,
        )?;
        Ok(Reply::decode(&v).unwrap())
    }
    fn step(
        &self,
        action: Action,
        run: impl FnOnce(&mut Live<'_>, Step<'_>) -> Result<Reply>,
    ) -> Result<Reply> {
        let hook = Hook {
            action,
            ..self.hook.clone()
        };
        let hook = Hook::decode(&hook.encode().unwrap()).unwrap();
        let v = self
            .f
            .service
            .event(&self.f.settings.root, &self.id, &hook, end(), |ctx, h| {
                let step = Step::take(ctx, h)?;
                run(ctx, step)
            })?;
        Ok(Reply::decode(&v).unwrap())
    }
    fn issue(&self) -> WaitId {
        let reply = self
            .step(self.hook.action.clone(), |ctx, mut step| {
                let clock = step.entry().clock;
                assert!(clock.now() >= clock.started() + 250);
                let Event::Wait { timeout_ms } = step.prepare().event else {
                    unreachable!()
                };
                let idle = stop::IdleWait::new(
                    clock.started(),
                    timeout_ms,
                    Some(ctx.pins.as_ref().unwrap().1.turn()),
                );
                assert_eq!(step.clean_head(), None);
                step.cache_head(None)?;
                step.pending(ctx, State::Idle(idle), 250)
            })
            .unwrap();
        let Reply::Pending { wait, .. } = reply else {
            panic!("expected wait")
        };
        wait
    }
    fn vote(&self, report: ReportId, accepted: bool) -> Result<()> {
        let action = Action::Verdict { report, accepted };
        assert!(self.call(action.clone(), end())?.matches_control(&action));
        Ok(())
    }
    fn revision(&self) -> Option<i64> {
        let root = self.f.settings.root.to_str().unwrap();
        let key = crate::consumers::Key::new(
            &squeal_store::layout::worktree_id_of_real_path(root),
            "s",
            self.hook.agent.as_str().unwrap(),
        )
        .unwrap();
        writer::snapshot(&self.f.service.scratch, StoreKind::Main, |tx| {
            let Some(c) = key.resolve(tx)? else {
                return Ok(None);
            };
            Ok(c.read(tx, Slot::Revision)?
                .stored()
                .and_then(|v| v.as_i64()))
        })
        .unwrap()
    }
}

#[path = "control_history.rs"]
mod history_effects;
#[path = "polls.rs"]
mod polls;
#[path = "control_slow.rs"]
mod slow;
#[path = "votes.rs"]
mod votes;
