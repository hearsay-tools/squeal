use super::*;
use crate::consumers::{Key, Slot, Turn};
use crate::service::faults::peer_clock::EventClock;
use squeal_hooks::ReportId;

struct Case {
    f: Fixture,
    id: String,
    who: Harness,
}
impl Case {
    fn new(who: Harness, config: &str, test: &str) -> Self {
        let case = Self::start(who, config, test);
        case.handle().evidence(end()).unwrap();
        case
    }
    fn start(who: Harness, config: &str, test: &str) -> Self {
        Self::configure(who, config, test, |_| {})
    }
    fn configure(
        who: Harness,
        config: &str,
        test: &str,
        setup: impl FnOnce(&mut Settings),
    ) -> Self {
        let mut f = Fixture::new();
        let s = &mut f.settings;
        let peer = std::env::var("SQUEAL_PEER_NODE").unwrap();
        s.node = std::env::var_os("SQUEAL_NODE").unwrap().into();
        s.bundle = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../plugins/claude-code/dist/cli/squeal.mjs"
        )
        .into();
        s.env.insert(
            "PATH".into(),
            squeal_worktree::path_first(&s.node, None).unwrap(),
        );
        fs::write(s.root.join("squeal.config.json"),format!(r#"{{"nodeTest":[{{"name":"app","node":"{peer}","include":["**/*.test.mjs"]}}],"coverage":{{"enabled":false}},{config}}}"#)).unwrap();
        fs::create_dir(s.root.join("node_modules")).unwrap();
        fs::write(s.root.join("x.test.mjs"), test).unwrap();
        setup(s);
        let id = f.register();
        Self { f, id, who }
    }
    fn handle(&self) -> crate::registration::Handle {
        self.f
            .service
            .registry
            .lock()
            .unwrap()
            .engine(&self.f.settings.root, end())
            .unwrap()
            .unwrap()
            .handle
            .clone()
    }
    fn wait_code(&self) {
        let handle = self.handle();
        wait(|| {
            let o = handle.last().unwrap();
            let code = o.analysis[0];
            assert!(!code.problem);
            code.revision == Some(o.revision) && !code.pending
        });
    }
    fn open(&self, agent: &str) -> Generation {
        let hook = Hook {
            harness: self.who,
            session: "s".into(),
            agent: agent.into(),
            action: Lifecycle::Open {
                process: None,
                origin: if self.who == Harness::Pi {
                    Origin::InTurn { primed: false }
                } else {
                    Origin::Start { source: None }
                },
            },
        };
        let reply = self
            .f
            .service
            .dispatch(
                Request::HookLifecycle {
                    root: self.f.settings.root.clone(),
                    hook,
                },
                end(),
            )
            .unwrap();
        let LifecycleReply::Opened(g) = LifecycleReply::decode(&reply).unwrap() else {
            panic!("expected registration")
        };
        g
    }
    fn turn(&self, agent: &str) -> Option<(Turn, Option<i64>)> {
        let wt =
            squeal_store::layout::worktree_id_of_real_path(self.f.settings.root.to_str().unwrap());
        writer::snapshot(&self.f.service.scratch, StoreKind::Main, |tx| {
            let Some(c) = Key::new(&wt, "s", agent)?.resolve(tx)? else {
                return Ok(None);
            };
            Ok(Some((
                c.turn(tx)?,
                c.read(tx, Slot::Leaving)?
                    .stored()
                    .and_then(|v| v["at"].as_i64()),
            )))
        })
        .unwrap()
    }
    fn request(&self, mut hook: Hook) -> Reply {
        hook.harness = self.who;
        call(&self.f, &self.id, hook).unwrap()
    }
    fn main(&self, active: bool) -> Reply {
        self.request(stop(
            "main",
            if self.who == Harness::Pi {
                Event::Settle
            } else {
                Event::Stop {
                    active,
                    guarded: false,
                }
            },
        ))
    }
    fn vote(&self, agent: &str, report: ReportId, accepted: bool) {
        let mut hook = prepare(agent, None);
        hook.action = Action::Verdict { report, accepted };
        assert!(matches!(self.request(hook), Reply::Verdict { .. }));
    }
}
/// `f` while the clock of a hook stands still: its 500 ms for the record and its
/// 2 s do not run out on a slow machine.
fn still<T>(f: impl FnOnce() -> T) -> T {
    let _clock = EventClock::start();
    f()
}
const REQUIRED: &str = r#""checks":[{"name":"suite","runner":"nodeTest","at":"stop"}]"#;
const RED: &str = "import test from 'node:test';test('red',()=>{throw Error('fail')});";

#[test]
#[ignore = "requires paired Node executables"]
fn concurrent_record_keeps_its_idle_turn_through_silent_fast_handoff() {
    let c = Case::new(Harness::ClaudeCode, REQUIRED, RED);
    let g = c.open("main");
    assert!(c.turn("main").unwrap().0.idle.is_some());
    let Reply::Pending { wait: fast, .. } = still(|| c.main(false)) else {
        panic!("expected grace")
    };
    let mut slow = None;
    c.f.service
        .event(
            &c.f.settings.root,
            &c.id,
            &prepare("main", Some(g.clone())),
            end(),
            |ctx, _| {
                let (consumer, p) = ctx.pins.as_ref().unwrap();
                ctx.book
                    .immediate(p, consumer, settlement::Action::RecordWait, end(), |_| {
                        Ok(true)
                    })
                    .unwrap();
                slow = Some(
                    ctx.book
                        .wait(p, receipts::WaitKind::Slow, end(), None)
                        .unwrap(),
                );
                Ok(Miss)
            },
        )
        .unwrap();
    let mut poll = prepare("main", None);
    poll.action = Action::Poll(fast);
    assert!(matches!(
        c.request(poll),
        Reply::Answer {
            answer: Answer::Silent,
            ..
        }
    ));
    let (turn, _) = c.turn("main").unwrap();
    assert_eq!(turn.holds, 0);
    assert!(turn.idle.unwrap().handoff_at.is_some());
    c.f.service
        .event(
            &c.f.settings.root,
            &c.id,
            &prepare("main", Some(g)),
            end(),
            |ctx, _| {
                let (consumer, p) = ctx.pins.as_ref().unwrap();
                let old = ctx.book.poll(p, &slow.unwrap()).unwrap();
                let next = ctx
                    .book
                    .immediate(p, consumer, settlement::Action::Prompt, end(), |_| Ok(true))
                    .unwrap();
                assert!(matches!(
                    ctx.book.claim(old, end()),
                    Err(receipts::Error::Stale)
                ));
                ctx.advance(next)?;
                Ok(Miss)
            },
        )
        .unwrap();
}

#[path = "recorded.rs"]
mod recorded;

#[path = "delivery.rs"]
mod delivery;

#[path = "policy.rs"]
mod policy;

impl Case {
    fn act(&self, agent: &str, action: settlement::Action) {
        let mut h = prepare(agent, None);
        h.harness = self.who;
        self.f
            .service
            .event(&self.f.settings.root, &self.id, &h, end(), |ctx, _| {
                let (c, p) = ctx.pins.as_ref().unwrap();
                let new = ctx
                    .book
                    .immediate(p, c, action, end(), |_| Ok(true))
                    .unwrap();
                ctx.advance(new)?;
                Ok(Miss)
            })
            .unwrap();
    }
    /// A subagent that has changed something: it hears everything (032-900).
    /// Its turn stays as `open` left it.
    fn editor(&self, agent: &str) {
        self.open(agent);
        self.changed();
    }
    fn changed(&self) {
        let mut ticket = self.f.service.writers[0]
            .submit(writer::Job::new("editor", writer::Priority::Edit, |tx| {
                tx.execute("DELETE FROM meta WHERE key GLOB 'reader:*'", [])
            }))
            .unwrap();
        wait(|| match ticket.poll() {
            None => false,
            Some(writer::Completion::Committed(rows)) => rows == 1,
            _ => panic!("the subagent has no such row"),
        });
    }
    fn refused(&self, mut hook: Hook) -> Refusal {
        hook.harness = self.who;
        call(&self.f, &self.id, hook)
            .err()
            .expect("unexpected successful reply")
    }
    fn child(&self, active: bool, fork: bool) -> Reply {
        self.request(stop("child", Event::SubagentStop { active, fork }))
    }
}
#[path = "beside_busy.rs"]
mod beside_busy;
#[path = "child.rs"]
mod child;
#[path = "envelope.rs"]
mod envelope;
#[path = "first_beside.rs"]
mod first_beside;
#[path = "first_dispatch_delivery.rs"]
mod first_dispatch_delivery;
#[path = "known_beside.rs"]
mod known_beside;
#[path = "moments.rs"]
mod moments;
#[path = "moved.rs"]
mod moved;

#[path = "moved_opening.rs"]
mod moved_opening;
#[path = "moved_revision.rs"]
mod moved_revision;
#[path = "moved_sides.rs"]
mod moved_sides;
#[path = "races.rs"]
mod races;
#[path = "readers.rs"]
mod readers;
#[path = "sides.rs"]
mod sides;

#[path = "passes.rs"]
mod passes;
