use super::*;
use crate::registration::Handle;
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
                e.files
                    .first()
                    .is_some_and(|f| f.phase == Some(squeal_scheduler::Phase::Settled))
            })
        });
    }
}
impl Session<'_> {
    fn idle(&self) -> Option<Idle> {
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
            _ => Event::EndTurn { continued },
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
    fn wake(&self, action: Action) -> ReportId {
        let reply = self.call(action).unwrap();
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
        assert!(text.as_str().unwrap().contains("first error"));
        id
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

#[path = "cuts.rs"]
mod cuts;
