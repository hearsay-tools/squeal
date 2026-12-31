//! 032-384 S1/S2: Pi and OpenCode turn ends on an exact History epoch while
//! stopped. The comparison is the consumer's durable turn under exclusion.
use super::*;
use crate::{
    consumers::{Key, Turn},
    socket::Request,
    writer::{self, Job, Priority},
};
use squeal_hooks::{Answer, Generation, Reply as Hooked};
use squeal_store::StoreKind;

const PENDING: &str =
    "INSERT INTO main.test_file_keys VALUES('@id','app','x.test.mjs','K',0,'queued');";

/// A Pi consumer opened on the held root's History epoch.
pub(super) struct Js {
    pub(super) f: Fixture,
    pub(super) epoch: String,
    pub(super) generation: Generation,
}

impl Js {
    pub(super) fn new(harness: Harness) -> Self {
        let f = Fixture::new();
        // As the shell History Fast tests: a real stop wait to poll through.
        let config = f.settings.root.join("squeal.config.json");
        fs::write(config, r#"{"stop":{"waitMs":1500}}"#).unwrap();
        f.hold();
        let epoch = history(&f.bind(BindPhase::Open));
        let opened = f.open(harness, &epoch).unwrap();
        let Ok(LifecycleReply::Opened(generation)) = LifecycleReply::decode(&opened) else {
            panic!("{opened:?}")
        };
        Self {
            f,
            epoch,
            generation,
        }
    }
    pub(super) fn hook(&self, harness: Harness, action: Action) -> Hook {
        Hook {
            harness,
            session: harness.name().into(),
            agent: "main".into(),
            action,
        }
    }
    pub(super) fn prepare(
        &self,
        harness: Harness,
        generation: Option<&Generation>,
        event: Event,
    ) -> Hook {
        let prepare = Prepare {
            generation: generation.cloned(),
            started_ms: crate::service::hooks::now().unwrap(),
            process: None,
            command: "squeal".into(),
            skill: None,
            event,
        };
        self.hook(harness, Action::Prepare(Box::new(prepare)))
    }
    pub(super) fn call(&self, epoch: &str, hook: Hook) -> Result<Hooked> {
        let request = Request::HistoryHook {
            root: self.f.settings.root.clone(),
            epoch: epoch.into(),
            hook,
        };
        let value = self.f.service.dispatch(request, end())?;
        Ok(Hooked::decode(&value).unwrap())
    }
    pub(super) fn send(&self, hook: Hook) -> Result<Hooked> {
        self.call(&self.epoch, hook)
    }
    pub(super) fn key(&self, harness: Harness) -> Key {
        let root = self.f.settings.root.to_str().unwrap();
        let wt = squeal_store::layout::worktree_id_of_real_path(root);
        Key::new(&wt, harness.name(), "main").unwrap()
    }
    pub(super) fn turn(&self, harness: Harness) -> Turn {
        writer::snapshot(&self.f.service.scratch, StoreKind::Main, |tx| {
            self.key(harness).resolve(tx)?.unwrap().turn(tx)
        })
        .unwrap()
    }
    pub(super) fn write(&self, sql: &str) {
        let id = self.key(Harness::Pi).identity().worktree_id.clone();
        let sql = sql.replace("@id", &id);
        let mut ticket = self.f.service.writers[0]
            .submit(Job::new("js", Priority::Edit, move |tx| {
                tx.execute_batch(&sql)?;
                crate::prove::prove(tx, &id)
            }))
            .unwrap();
        repo::wait(|| match ticket.poll() {
            None => false,
            Some(writer::Completion::Committed(())) => true,
            _ => panic!("fixture write"),
        });
    }
}

pub(super) fn text(reply: &Hooked) -> String {
    format!("{:?}", reply.encode())
}

const STOPPED: &str = "The daemon is stopped until `squeal start`";

/// A turn-end answer: (report, shown text).
pub(super) fn report(reply: Hooked) -> (Option<squeal_hooks::ReportId>, Option<String>) {
    let shown = |a: &Answer| match a {
        Answer::Report(t) => t.as_ref().map(|t| t.as_str().unwrap().to_owned()),
        _ => panic!("unexpected answer"),
    };
    match &reply {
        Hooked::Answer { report, answer, .. } | Hooked::PiAnswer { report, answer, .. } => {
            (report.clone(), shown(answer))
        }
        _ => panic!("{}", text(&reply)),
    }
}

/// The host's turn start: Pi's run, OpenCode's prompt. While stopped it
/// renews the generation and offers the stopped notice under a report.
pub(super) fn begin(
    js: &Js,
    harness: Harness,
    g: &Generation,
) -> (Generation, squeal_hooks::ReportId) {
    let event = match harness {
        Harness::Pi => Event::Run,
        _ => Event::Prompt { interactive: true },
    };
    let reply = js.send(js.prepare(harness, Some(g), event)).unwrap();
    let Hooked::Renewed {
        prior,
        generation,
        report,
        ..
    } = &reply
    else {
        panic!("{}", text(&reply))
    };
    assert!(prior == g);
    assert!(text(&reply).contains(STOPPED), "{}", text(&reply));
    assert!(js.turn(harness).idle.is_none(), "{harness:?}");
    (generation.clone(), report.clone())
}

pub(super) fn vote(js: &Js, harness: Harness, report: squeal_hooks::ReportId, accepted: bool) {
    let reply = js.send(js.hook(harness, Action::Verdict { report, accepted }));
    assert!(
        matches!(reply, Ok(Hooked::Verdict { accepted: a, .. }) if a == accepted),
        "{harness:?}"
    );
}

/// A turn begun on History with its notice accepted: the generation to end it.
pub(super) fn in_turn(js: &Js, harness: Harness) -> Generation {
    let (g, report) = begin(js, harness, &js.generation);
    vote(js, harness, report, true);
    g
}

pub(super) fn settle(js: &Js, harness: Harness, g: &Generation) -> Result<Hooked> {
    let event = match harness {
        Harness::Pi => Event::Settle,
        _ => Event::Stop {
            active: false,
            guarded: false,
        },
    };
    js.send(js.prepare(harness, Some(g), event))
}

/// S1: the stopped notice stays owed at the turn start until the host
/// accepts it; the turn end completes the turn silently (no validation to
/// report) and records the idle End, on History and with no engine.
#[test]
fn the_turn_end_completes_and_the_notice_stays_owed_until_accepted() {
    for harness in [Harness::Pi, Harness::OpenCode] {
        let js = Js::new(harness);
        let (g, first) = begin(&js, harness, &js.generation);
        vote(&js, harness, first, false);
        let (none, shown) = report(settle(&js, harness, &g).unwrap());
        assert!(none.is_none() && shown.is_none(), "{harness:?}: {shown:?}");
        assert!(js.turn(harness).idle.is_some(), "{harness:?}");
        // Rejected: the next turn start offers it again under a new report.
        let (g, again) = begin(&js, harness, &g);
        vote(&js, harness, again, true);
        let reply = settle(&js, harness, &g).unwrap();
        assert!(!text(&reply).contains(STOPPED), "{}", text(&reply));
        let (none, shown) = report(reply);
        assert!(none.is_none() && shown.is_none(), "{harness:?}: {shown:?}");
        assert!(js.turn(harness).idle.is_some(), "{harness:?}");
        // Accepted: the next turn start renews no generation and is quiet.
        let event = match harness {
            Harness::Pi => Event::Run,
            _ => Event::Prompt { interactive: true },
        };
        let reply = js.send(js.prepare(harness, Some(&g), event)).unwrap();
        assert!(!text(&reply).contains(STOPPED), "{}", text(&reply));
        assert!(!matches!(reply, Hooked::Renewed { .. }), "{}", text(&reply));
        assert!(js.f.engine().is_none());
    }
}

/// Only the durable generation on this exact epoch: a missing or stale
/// generation, another epoch, or an engine since `start` is refused, and
/// a refused turn end leaves the turn open.
#[test]
fn the_turn_end_needs_the_exact_generation_and_epoch() {
    let js = Js::new(Harness::Pi);
    let stale = js.generation.clone();
    let g = in_turn(&js, Harness::Pi);
    assert_eq!(
        settle(&js, Harness::Pi, &stale).err(),
        Some(Refusal::Conflict)
    );
    let none = js.prepare(Harness::Pi, None, Event::Settle);
    assert_eq!(js.send(none).err(), Some(Refusal::Conflict));
    let other = format!("h{}", "0".repeat(32));
    let hook = js.prepare(Harness::Pi, Some(&g), Event::Settle);
    assert_eq!(js.call(&other, hook).err(), Some(Refusal::Conflict));
    assert!(js.turn(Harness::Pi).idle.is_none());
    fs::remove_file(js.f.mark()).unwrap();
    js.f.register();
    assert_eq!(settle(&js, Harness::Pi, &g).err(), Some(Refusal::Conflict));
    assert!(js.turn(Harness::Pi).idle.is_none());
}

/// A pending fast check parks a bounded continuation on this service: a
/// poll from other inputs or a spent token is refused, a cancel wins and
/// leaves the turn open, and an expired token is gone.
#[test]
fn pending_turn_ends_poll_cancel_and_expire_without_effects() {
    let js = Js::new(Harness::Pi);
    let g = in_turn(&js, Harness::Pi);
    js.write(PENDING);
    let Ok(Hooked::Pending { wait, .. }) = settle(&js, Harness::Pi, &g) else {
        panic!("expected a pending turn end")
    };
    // The same token from another consumer's inputs.
    let foreign = js.hook(Harness::OpenCode, Action::Poll(wait.clone()));
    assert!(js.send(foreign).is_err());
    std::thread::sleep(Duration::from_millis(120));
    let next = js
        .send(js.hook(Harness::Pi, Action::Poll(wait.clone())))
        .unwrap();
    // A spent token is never reused, whatever the poll returned.
    let lost = js.send(js.hook(Harness::Pi, Action::Poll(wait)));
    assert_eq!(lost.err(), Some(Refusal::Conflict));
    let Hooked::Pending { wait, .. } = next else {
        panic!("{}", text(&next))
    };
    let cancelled = js
        .send(js.hook(Harness::Pi, Action::Cancel(wait.clone())))
        .unwrap();
    assert!(matches!(cancelled, Hooked::Cancelled(id) if id == wait));
    let after = js.send(js.hook(Harness::Pi, Action::Poll(wait)));
    assert_eq!(after.err(), Some(Refusal::Conflict));
    assert!(js.turn(Harness::Pi).idle.is_none());
    // Past the Fast budget (entry + 2 s) the continuation is gone.
    let Ok(Hooked::Pending { wait, .. }) = settle(&js, Harness::Pi, &g) else {
        panic!("expected a pending turn end")
    };
    std::thread::sleep(Duration::from_millis(2100));
    let expired = js.send(js.hook(Harness::Pi, Action::Poll(wait)));
    assert_eq!(expired.err(), Some(Refusal::Conflict));
    assert!(js.turn(Harness::Pi).idle.is_none());
    assert!(js.f.engine().is_none());
}

/// S2: EndTurn on History ends the turn with no stopped text.
#[test]
fn end_turn_on_history_ends_the_turn_without_the_notice() {
    for harness in [Harness::Pi, Harness::OpenCode] {
        let js = Js::new(harness);
        let g = in_turn(&js, harness);
        let event = Event::EndTurn {
            continued: false,
            stop: None,
        };
        let reply = js.send(js.prepare(harness, Some(&g), event)).unwrap();
        assert!(!text(&reply).contains(STOPPED), "{}", text(&reply));
        assert!(
            matches!(
                &reply,
                Hooked::Answer {
                    answer: Answer::Silent | Answer::EndTurn { ended: true, .. },
                    ..
                } | Hooked::PiAnswer {
                    answer: Answer::Silent,
                    ..
                }
            ),
            "{}",
            text(&reply)
        );
        assert!(js.turn(harness).idle.is_some(), "{harness:?}");
        assert!(js.f.engine().is_none());
    }
}
