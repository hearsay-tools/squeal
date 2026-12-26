use super::*;
use crate::{
    registration::Handle,
    waiter_lock::{keep_going, now_ms},
};
use squeal_hooks::{
    ReportId,
    stop::{Idle, Saved},
};
use std::path::PathBuf;

const RED: &str = "import test from 'node:test';test('first error',()=>{throw Error('broken')});";
const FILE: &str = "app\0x.test.mjs";

struct Live {
    f: Fixture,
    id: String,
    handle: Handle,
}
impl Live {
    fn new() -> Self {
        let mut f = Fixture::new();
        let node = PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap());
        let peer = std::env::var("SQUEAL_PEER_NODE").unwrap();
        f.settings.env.insert(
            "PATH".into(),
            squeal_worktree::path_first(&node, None).unwrap(),
        );
        f.settings.node = node;
        f.settings.bundle = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../plugins/claude-code/dist/cli/squeal.mjs"
        )
        .into();
        let root = &f.settings.root;
        fs::write(root.join("squeal.config.json"),format!(r#"{{"nodeTest":[{{"name":"app","node":"{peer}","include":["**/*.test.mjs"]}}],"coverage":{{"enabled":false}},"lint":{{"enabled":false}},"complexity":{{"enabled":false}}}}"#)).unwrap();
        fs::create_dir(root.join("node_modules")).unwrap();
        fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
        let id = f.register();
        let handle = f
            .service
            .registry
            .lock()
            .unwrap()
            .active(root, &id, end())
            .unwrap()
            .handle
            .clone();
        handle.evidence(end()).unwrap();
        Self { f, id, handle }
    }
    fn session(&self, name: &str, h: Harness) -> Session<'_> {
        Session::new(&self.f, &self.id, name, h)
    }
    fn edit(&self, test: &str) {
        fs::write(self.f.settings.root.join("x.test.mjs"), test).unwrap();
    }
    fn settled(&self) {
        wait(|| {
            self.handle.hook_status(end()).is_ok_and(|e| {
                // A new failure has run once more (032-904).
                !e.looks_again
                    && e.files
                        .first()
                        .is_some_and(|f| f.phase == Some(squeal_scheduler::Phase::Settled))
            })
        });
    }
}
impl Session<'_> {
    pub(super) fn idle(&self) -> Option<Idle> {
        self.read(|tx, pin| {
            Ok(pin
                .turn(tx)?
                .idle
                .as_ref()
                .map(|i| settlement::idle(i).unwrap()))
        })
    }
    fn end(&self, continued: bool) -> Idle {
        let event = match self.who.harness {
            Harness::Codex => Event::Interrupt,
            Harness::Antigravity => Event::Stop {
                active: true,
                guarded: true,
            },
            _ => Event::EndTurn {
                continued,
                stop: None,
            },
        };
        let Reply::Answer {
            report: None,
            answer,
            ..
        } = self.call(self.action(event, 0)).unwrap()
        else {
            panic!("expected end")
        };
        assert!(
            answer
                == if self.who.harness == Harness::OpenCode {
                    Answer::EndTurn { ended: true }
                } else {
                    Answer::Silent
                }
        );
        let idle = self.idle().unwrap();
        assert_eq!(idle.handoff_ms, None);
        idle
    }
    fn end_late(&self, stop: i64) -> Option<Refusal> {
        let event = Event::EndTurn {
            continued: false,
            stop: Some(stop),
        };
        self.call(self.action(event, 0)).err()
    }
    fn wake(&self, action: Action) -> ReportId {
        self.report(action).0
    }
    fn report(&self, action: Action) -> (ReportId, String) {
        let mut reply = self.call(action).unwrap();
        // A run began or ended under this look.
        while let Reply::Pending { wait, .. } = reply {
            reply = self.call(Action::Poll(wait)).unwrap();
        }
        let Reply::Answer {
            generation: Some(g),
            report: Some(id),
            answer,
        } = reply
        else {
            panic!("expected wake")
        };
        assert!(g == self.who.action);
        let text = match (self.who.harness, answer) {
            (Harness::ClaudeCode, Answer::Wake(t))
            | (Harness::Pi | Harness::OpenCode, Answer::Text(Some(t))) => t,
            _ => panic!("wrong answer family"),
        };
        let text = text.as_str().unwrap();
        assert!(text.contains("first error"));
        (id, text.into())
    }
    fn vote(&self, report: ReportId, accepted: bool) {
        let action = Action::Verdict { report, accepted };
        assert!(self.call(action.clone()).unwrap().matches_control(&action));
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn plain_ends_capture_untold_but_continued_waits_only_for_pending() {
    let l = Live::new();
    let sessions = [
        Harness::Codex,
        Harness::Antigravity,
        Harness::Pi,
        Harness::OpenCode,
    ]
    .map(|h| l.session(h.name(), h));
    l.edit(RED);
    l.settled();
    for s in &sessions {
        let idle = s.end(false);
        assert!(matches!(
            idle.owed.get(&FILE.into()),
            Some(Saved::Key(Some(_)))
        ));
    }
    let oc = &sessions[3];
    assert!(oc.end(true).owed.is_empty());
    let w = oc.park();
    oc.call(Action::Cancel(w)).unwrap();
    assert!(oc.end(false).owed.contains_key(&FILE.into()));
    for s in &sessions[2..] {
        let before = s.contact();
        let wake = s.wake(s.wait());
        assert!(s.idle().is_some());
        s.vote(wake, false);
        assert_eq!(before, s.contact());
        let wake = s.wake(s.wait());
        s.vote(wake, true);
        assert!(s.idle().is_none());
        assert!(s.contact().1.is_some());
        assert!(s.end(false).owed.is_empty());
        let w = s.park();
        s.call(Action::Cancel(w)).unwrap();
    }
}

/// 032-562: `f` before each last comparison, with its number.
fn before_each(n: usize, f: std::rc::Rc<dyn Fn(usize)>) {
    crate::registration::BEFORE_CONFIRM.set(Some(Box::new(move || {
        f(n);
        before_each(n + 1, f);
    })));
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_end_reads_again_when_its_evidence_moved() {
    let l = std::rc::Rc::new(Live::new());
    let s = l.session("pi", Harness::Pi);
    let live = l.clone();
    before_each(
        1,
        std::rc::Rc::new(move |n| {
            if n == 1 {
                live.edit(RED);
            }
        }),
    );
    let idle = s.end(false);
    crate::registration::BEFORE_CONFIRM.take();
    assert!(idle.owed.contains_key(&FILE.into()) || idle.new_test_files);
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_end_whose_every_read_moves_is_refused_in_time_and_records_nothing() {
    let l = std::rc::Rc::new(Live::new());
    let s = l.session("pi", Harness::Pi);
    let (live, seen) = (l.clone(), std::rc::Rc::new(std::cell::Cell::new(0)));
    let count = seen.clone();
    before_each(
        1,
        std::rc::Rc::new(move |n| {
            count.set(n);
            // Settled again before the next read, which is then a fresh one.
            live.edit(&format!("{RED}//{n}"));
        }),
    );
    let event = Event::EndTurn {
        continued: false,
        stop: None,
    };
    let began = Instant::now();
    let reply = s.call_by(s.action(event, 0), began + Duration::from_millis(1800));
    crate::registration::BEFORE_CONFIRM.take();
    assert!(began.elapsed() < Duration::from_millis(1850));
    assert!((1..=10).contains(&seen.get()), "{}", seen.get());
    assert_eq!(reply.is_ok(), s.idle().is_some());
}

/// 032-510: the waiter's end of a turn whose fast Stop did get through.
#[test]
#[ignore = "requires paired Node executables"]
fn a_late_claude_end_leaves_the_fast_stops_end_alone() {
    let l = Live::new();
    let s = l.session("s", Harness::ClaudeCode);
    let stop = Event::Stop {
        active: false,
        guarded: false,
    };
    s.call(s.action(stop, 0)).unwrap();
    let fast = s.idle().expect("the fast Stop's end");
    assert!(fast.owed.is_empty());
    l.edit(RED);
    l.settled();
    assert_eq!(s.end_late(now_ms()), Some(Refusal::Conflict));
    assert_eq!(s.idle(), Some(fast));
}

/// 032-510: the mark is read again inside the write of the late end.
#[test]
#[ignore = "requires paired Node executables"]
fn a_late_claude_end_is_refused_once_a_hook_ran_since_its_stop() {
    let l = Live::new();
    let s = l.session("s", Harness::ClaudeCode);
    let (scratch, key) = (
        &l.f.service.scratch,
        &s.read(|_, pin| Ok(pin.key().clone())),
    );
    let stop = now_ms();
    keep_going(scratch, key).unwrap();
    assert_eq!(s.end_late(stop), Some(Refusal::Conflict));
    assert!(s.idle().is_none());
    // A mark that cannot be read is no proof of a stop.
    let id = key.identity();
    let name = squeal_keys::digest::sha256_hex(&[
        scratch.clone_id().as_bytes(),
        b"\0",
        id.worktree_id.as_bytes(),
        b"\0",
        id.session_id.as_bytes(),
        b"\0main",
    ]);
    let socket = scratch.socket().unwrap();
    let mark = socket.with_file_name(format!("waiter-{name}.going"));
    let later = now_ms() + 1;
    let whole = fs::read(&mark).unwrap();
    fs::write(&mark, "").unwrap();
    assert_eq!(s.end_late(later), Some(Refusal::Conflict));
    fs::write(&mark, whole).unwrap();
    assert_eq!(s.end_late(later), None);
    assert!(s.idle().is_some());
    fs::remove_file(mark).unwrap();
}

#[path = "cuts.rs"]
mod cuts;

#[test]
#[ignore = "requires paired Node executables"]
fn unrelated_flight_does_not_delay_or_make_a_historical_wake_current() {
    let l = Live::new();
    let s = l.session("s", Harness::OpenCode);
    l.edit(RED);
    l.settled();
    let before = s.end(false);
    fs::write(l.f.settings.root.join("y.test.mjs"), cuts::BLOCK).unwrap();
    wait(|| l.handle.temp().join("entered").exists());
    let (id, text) = s.report(s.wait());
    assert!(text.contains("stale"), "{text}");
    s.vote(id, false);
    assert_eq!(s.idle(), Some(before));
    fs::write(l.handle.temp().join("go"), "").unwrap();
    wait(|| {
        l.handle.hook_status(end()).is_ok_and(|e| {
            e.files.len() == 2
                && e.files
                    .iter()
                    .all(|f| f.phase == Some(squeal_scheduler::Phase::Settled))
        })
    });
    let id = s.wake(s.wait());
    s.vote(id, true);
    let after = s.end(false);
    assert!(!after.owed.contains_key(&FILE.into()));
    assert!(after.owed.contains_key(&"app\0y.test.mjs".into()));
}

#[test]
#[ignore = "requires paired Node executables"]
fn lost_wake_expires_without_contact_or_telling_and_the_retry_tells_once() {
    let l = Live::new();
    let s = l.session("lost", Harness::OpenCode);
    l.edit(RED);
    l.settled();
    let before = s.end(false);
    let contact = s.contact();
    let by = Instant::now() + Duration::from_secs(2);
    let Reply::Answer {
        report: Some(lost),
        answer: Answer::Text(Some(_)),
        ..
    } = s.call_by(s.wait(), by).unwrap()
    else {
        panic!("expected a held answer")
    };
    // Lose the answer. Let the actual operation bound expire, without
    // ending the turn or changing the consumer generation.
    thread::sleep(by.saturating_duration_since(Instant::now()));
    assert_eq!(s.contact(), contact);
    assert_eq!(s.idle(), Some(before));
    let id = s.wake(s.wait());
    assert!(matches!(
        s.call(Action::Verdict {
            report: lost,
            accepted: true
        }),
        Err(Refusal::Conflict)
    ));
    s.vote(id, true);
    assert!(s.end(false).owed.is_empty());
    let wait = s.park();
    s.call(Action::Cancel(wait)).unwrap();
}

#[path = "admission.rs"]
mod admission;
#[path = "moved_revision.rs"]
mod moved_revision;
