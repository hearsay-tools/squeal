use super::*;
use crate::settlement::Action as Write;

pub(super) const BLOCK: &str = r#"import test from 'node:test';
import {existsSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {setTimeout} from 'node:timers/promises';
test('first error',async()=>{
 const dir=tmpdir();writeFileSync(dir+'/entered','');
 const end=Date.now()+15000;
 while(!existsSync(dir+'/go')){if(Date.now()>end)throw Error('gate');await setTimeout(10)}
 throw Error('broken');
});"#;
impl Live {
    pub(super) fn blocked(&self) {
        self.edit(BLOCK);
        wait(|| self.handle.temp().join("entered").exists());
    }
    pub(super) fn release(&self) {
        fs::write(self.handle.temp().join("go"), "").unwrap();
        self.settled();
    }
}
impl Session<'_> {
    // Real 103 turn operations in place of a sibling driver's decisions.
    fn apply(&self, action: Write) {
        self.f
            .service
            .event(
                &self.f.settings.root,
                &self.registration,
                &self.hook(self.wait()),
                end(),
                |ctx, _| {
                    assert_eq!(
                        hooks::drive::immediate(ctx, action, |_| Ok(true))?,
                        hooks::drive::Applied::Done
                    );
                    Ok(Miss)
                },
            )
            .unwrap();
    }
    pub(super) fn seed(&self, idle: Idle) {
        self.apply(Write::End {
            at_revision: idle.revision,
            idle,
        })
    }
    fn mark(&self) -> Option<squeal_json::Value> {
        self.read(|tx, pin| Ok(pin.view(tx)?.mark().cloned()))
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn quiet_trim_then_commit_wakes_only_the_unmoved_key_and_never_advances_the_mark() {
    let l = Live::new();
    let s = l.session("s", Harness::OpenCode);
    let old = l.session("old", Harness::ClaudeCode);
    let birth = l.session("birth", Harness::ClaudeCode);
    l.blocked();
    let current = s.end(true);
    assert!(matches!(
        current.owed.get(&FILE.into()),
        Some(Saved::Key(Some(_)))
    ));
    let mut before = current.clone();
    before.owed.insert("app\0gone".into(), Saved::Legacy);
    before.handoff_ms = Some(51);
    s.seed(before.clone());
    let contact = s.contact();
    let mark = s.mark();
    let w = s.park();
    before.owed.remove(&"app\0gone".into());
    assert_eq!(s.idle(), Some(before));
    assert_eq!(s.contact(), contact);
    let rev = current.revision.unwrap();
    for (consumer, revision) in [(&birth, rev), (&old, rev - 1)] {
        // The slow listing saved no file at this cut, only the birth bound.
        consumer.apply(Write::End {
            at_revision: None,
            idle: Idle {
                revision: Some(revision),
                new_test_files: true,
                ..Default::default()
            },
        });
    }
    let b = birth.park();
    let o = old.park();
    l.release();
    let id = s.wake(Action::Poll(w));
    s.vote(id, true);
    assert_eq!(mark, s.mark());
    assert!(s.idle().is_none());
    let id = birth.wake(Action::Poll(b));
    birth.vote(id, true);
    let o = pending(old.call(Action::Poll(o)).unwrap());
    old.call(Action::Cancel(o)).unwrap();
    assert!(old.idle().unwrap().new_test_files);
}

#[test]
#[ignore = "requires paired Node executables"]
fn actual_rekey_after_trim_leaves_the_new_failure_for_an_ordinary_boundary() {
    let l = Live::new();
    let s = l.session("s", Harness::OpenCode);
    l.blocked();
    let mut prior = s.end(true);
    let k = prior.owed.get(&FILE.into()).unwrap().clone();
    prior.owed.insert("app\0gone".into(), Saved::Key(None));
    s.seed(prior);
    let w = s.park();
    assert_eq!(s.idle().unwrap().owed.len(), 1);
    l.edit(RED);
    l.release();
    wait(|| {
        l.handle.hook_status(end()).is_ok_and(|e| {
            e.files.first().is_some_and(|f| {
                f.phase == Some(squeal_scheduler::Phase::Settled)
                    && Saved::Key(Some(f.key.clone().into())) != k
            })
        })
    });
    let w = pending(s.call(Action::Poll(w)).unwrap());
    assert!(s.idle().unwrap().owed.is_empty());
    let w = pending(s.call(Action::Poll(w)).unwrap());
    s.call(Action::Cancel(w)).unwrap();
    let next = s.end(false);
    assert_ne!(next.owed[&FILE.into()], k);
    let id = s.wake(s.wait());
    s.vote(id, true);
}

#[test]
#[ignore = "requires paired Node executables"]
fn identical_idle_after_prompt_or_hold_cannot_validate_an_old_wait_or_vote() {
    let l = Live::new();
    let s = l.session("s", Harness::ClaudeCode);
    let interrupted = s.park();
    s.call(Action::Cancel(interrupted.clone())).unwrap();
    let next = s.park();
    l.edit(RED);
    l.settled();
    let f = l.handle.evidence(end()).unwrap();
    let mut idle = Idle {
        revision: Some(f.revision as u64),
        handoff_ms: Some(100),
        ..Default::default()
    };
    idle.owed.insert(FILE.into(), Saved::Key(None));
    s.seed(idle.clone());
    let next = pending(s.call(Action::Poll(next)).unwrap());
    assert!(s.idle().unwrap().owed.is_empty()); // null is not K
    idle.owed.insert(FILE.into(), Saved::Legacy);
    s.seed(idle.clone());
    assert!(matches!(
        s.call(Action::Poll(interrupted)),
        Err(Refusal::Conflict)
    ));
    s.apply(Write::TakeHold {
        holds: 0,
        handoff_ms: 100,
        revision: f.revision as u64,
    });
    s.seed(idle.clone());
    assert!(matches!(s.call(Action::Poll(next)), Err(Refusal::Conflict)));
    let mark = s.mark();
    let before = s.contact();
    // Same generation, revision, handoff ms and idle slot before and after.
    s.apply(Write::Prompt);
    s.seed(idle.clone());
    let lost = s.wake(s.wait());
    s.apply(Write::Prompt);
    s.seed(idle.clone());
    assert!(matches!(
        s.call(Action::Verdict {
            report: lost,
            accepted: true
        }),
        Err(Refusal::Conflict)
    ));
    assert_eq!(s.mark(), mark);
    assert_eq!(s.contact(), before);
    assert_eq!(s.idle(), Some(idle));
    let id = s.wake(s.wait());
    s.vote(id, true);
    let w = s.park();
    s.call(Action::Cancel(w)).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn completion_between_trim_read_and_write_invalidates_the_guard_and_wakes_next_poll() {
    use crate::{
        hook_read::Owner,
        hook_read::{Mode, Plan, Request},
    };
    use squeal_hooks::stop::{IdleAction, IdleWait};
    let l = Live::new();
    let s = l.session("s", Harness::OpenCode);
    l.blocked();
    let mut before = s.end(true);
    let wait = s.park();
    before.owed.insert("app\0gone".into(), Saved::Legacy);
    s.seed(before.clone());
    // Split a 122 -> 103 trim at submission. The result changes without
    // changing the saved key, revision, receipt epoch or prior idle bytes.
    l.f.service
        .event(
            &l.f.settings.root,
            &l.id,
            &s.hook(s.wait()),
            end(),
            |ctx, _| {
                let owner =
                    Owner::bind(ctx.scratch, ctx.engine().unwrap(), ctx.settings, &l.id).unwrap();
                let (pin, receipt) = ctx.pins.as_ref().unwrap();
                let req = Request {
                    writing: None,
                    pin,
                    turn: receipt.turn(),
                    harness: s.who.harness,
                    endpoint: true,
                    process: None,
                    command: &"sq".into(),
                    at: hooks::now()?,
                    end: ctx.deadline,
                };
                let (action, guard) = req
                    .observe(
                        ctx.scratch,
                        Mode::Pending(&owner),
                        ctx.presence()?,
                        Plan::Facts,
                        |read| {
                            read.recheck()?;
                            let facts = read.facts.unwrap();
                            assert_eq!(facts.idle.as_ref(), Some(&before));
                            let mut probe = IdleWait::new(0, 60_000, Some(receipt.turn()));
                            let IdleAction::Pending {
                                trim: Some(next), ..
                            } = probe.poll(
                                0,
                                Some(&facts.view(None)),
                                &before,
                                &facts.files(),
                                &facts.entries(),
                            )
                            else {
                                panic!("expected quiet trim")
                            };
                            assert!(next.owed.contains_key(&FILE.into()));
                            Ok((
                                Write::Trim {
                                    prior: before.clone(),
                                    next,
                                },
                                read.guard,
                            ))
                        },
                    )
                    .unwrap();
                l.release();
                assert_eq!(
                    hooks::drive::immediate(ctx, action, move |tx| guard.revalidate(tx)),
                    Err(Refusal::Conflict)
                );
                Ok(Miss)
            },
        )
        .unwrap();
    assert_eq!(s.idle(), Some(before.clone()));
    assert!(matches!(s.call(s.wait()), Err(Refusal::Busy)));
    let id = s.wake(Action::Poll(wait));
    s.vote(id, false);
    assert_eq!(s.idle(), Some(before));
    let id = s.wake(s.wait());
    s.vote(id, true);
    assert!(s.idle().is_none());
}

#[path = "movement.rs"]
mod movement;

#[path = "withdrawn.rs"]
mod withdrawn;
