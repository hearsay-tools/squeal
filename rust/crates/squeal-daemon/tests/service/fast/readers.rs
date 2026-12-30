//! 032-900: a subagent that has changed nothing hears nothing after its start
//! message. Its answer goes to its parent, not to Squeal. From its first change
//! on it hears everything, what it missed first.
use super::*;

const GREEN: &str = "import test from 'node:test';test('red',()=>{});";
const BLOCKS: &str = r#""stop":{"blockOnKnownFailures":true}"#;
const NAME: &str = "x.test.mjs";

impl Case {
    fn readers(who: Harness, config: &str) -> Self {
        let c = Self::new(who, config, GREEN);
        c.ran("ready", false);
        c.starts("main");
        c
    }
    /// Registers the agent. It hears its start message and nothing else.
    fn starts(&self, agent: &str) -> String {
        let g = self.open(agent);
        let mut hook = prepare(agent, Some(g));
        self.event(
            &mut hook,
            match agent {
                "main" => Event::Start { source: None },
                _ => Event::SubagentStart { source: None },
            },
        );
        self.says(hook).expect("its start message")
    }
    fn event(&self, hook: &mut Hook, event: Event) {
        let Action::Prepare(p) = &mut hook.action else {
            unreachable!()
        };
        (p.started_ms, p.event) = (hooks::now().unwrap(), event);
    }
    /// The text of the answer, which the agent takes.
    fn says(&self, hook: Hook) -> Option<String> {
        let agent = hook.agent.as_str().unwrap().to_owned();
        let session = hook.session.clone();
        let mut reply = self.request(hook);
        while let Reply::Pending { wait, retry_ms } = reply {
            std::thread::sleep(Duration::from_millis(retry_ms.into()));
            let mut poll = prepare(&agent, None);
            poll.session = session.clone();
            poll.action = Action::Poll(wait);
            reply = self.request(poll);
        }
        let Reply::Answer { report, answer, .. } = reply else {
            panic!("expected an answer")
        };
        if let Some(report) = report {
            let mut vote = prepare(&agent, None);
            vote.session = session;
            vote.action = Action::Verdict {
                report,
                accepted: true,
            };
            assert!(matches!(self.request(vote), Reply::Verdict { .. }));
        }
        match answer {
            Answer::Context(t) | Answer::Block(t) | Answer::Deny(t) => {
                Some(t.as_str().unwrap().into())
            }
            Answer::Silent => None,
            _ => panic!("another answer"),
        }
    }
    fn hear(&self, agent: &str, event: Event) -> Option<String> {
        let mut hook = prepare(agent, None);
        self.event(&mut hook, event);
        self.says(hook)
    }
    fn before(&self, agent: &str, tool: &str) -> Option<String> {
        self.calls(agent, tool, false)
    }
    fn calls(&self, agent: &str, tool: &str, stays: bool) -> Option<String> {
        let cwd = self.f.settings.root.to_str().unwrap().into();
        let command = (tool == "Bash").then(|| "true".into());
        let tool = tool.into();
        let event = Event::Before {
            tool,
            command,
            cwd,
            stays,
        };
        self.hear(agent, event)
    }
    fn after(&self, agent: &str, edited: bool) -> Option<String> {
        let event = match self.who {
            Harness::Codex => Event::PostToolUse,
            _ => Event::PostToolBatch { edited },
        };
        self.hear(agent, event)
    }
    /// One call of a tool that only reads.
    fn reads(&self, agent: &str) -> Option<String> {
        assert!(self.before(agent, "Read").is_none());
        self.after(agent, false)
    }
    fn stops(&self, agent: &str) -> Option<String> {
        let (active, fork) = (false, false);
        self.hear(agent, Event::SubagentStop { active, fork })
    }
    /// The file is written, and its run has ended.
    fn ran(&self, mark: &str, fails: bool) {
        self.writes(mark, fails);
        self.settled(fails);
    }
    fn writes(&self, mark: &str, fails: bool) {
        let text = if fails { RED } else { GREEN };
        fs::write(self.f.settings.root.join(NAME), format!("{text}// {mark}")).unwrap();
    }
    fn settled(&self, fails: bool) {
        let request = || Request::Status {
            root: self.f.settings.root.clone(),
            registration: self.id.clone(),
            files: true,
        };
        std::thread::sleep(Duration::from_millis(300));
        wait(|| {
            let Ok(v) = self.f.service.dispatch(request(), end()) else {
                return false;
            };
            let file = &v["files"][0];
            v["observation"]["ready"].as_bool() == Some(true)
                && file["current"].as_bool() == Some(true)
                && file["known"]["fail"] == i64::from(fails)
        });
    }
}

fn held(text: Option<String>) {
    let text = text.expect("the known failure");
    assert!(text.contains(NAME), "{text}");
}

fn failure(text: Option<String>) {
    let text = text.expect("the failure");
    assert!(text.contains("FAIL") && text.contains(NAME), "{text}");
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_subagent_that_changed_nothing_hears_nothing_and_is_not_held() {
    for config in [BLOCKS, REQUIRED] {
        let c = Case::readers(Harness::ClaudeCode, config);
        for agent in ["one", "two", "three"] {
            c.starts(agent);
        }
        if config == BLOCKS {
            c.ran("broken", true);
        } else {
            c.writes("a required group that waits", true);
            std::thread::sleep(Duration::from_millis(600));
        }
        for agent in ["one", "two"] {
            assert_eq!(c.reads(agent), None);
            assert_eq!(c.hear(agent, Event::Prompt { interactive: true }), None);
            assert_eq!(c.reads(agent), None);
        }
        for agent in ["one", "two", "three"] {
            assert_eq!(c.stops(agent), None);
            assert!(c.turn(agent).is_none());
        }
        if config == BLOCKS {
            failure(c.reads("main"));
        }
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_file_tool_brings_what_the_subagent_missed_once() {
    let c = Case::readers(Harness::ClaudeCode, BLOCKS);
    c.starts("child");
    c.starts("reader");
    c.ran("broken", true);
    assert_eq!(c.reads("child"), None);
    // A regression still refuses the first edit.
    let told = [c.before("child", "Edit"), c.after("child", true)];
    let told: Vec<_> = told.into_iter().flatten().collect();
    assert_eq!(told.len(), 1, "{told:?}");
    failure(told.into_iter().next());
    // It only reads from here on, and hears the rest all the same.
    c.ran("repaired", false);
    assert!(c.reads("child").unwrap().contains("PASS"));
    c.ran("broken again", true);
    failure(c.stops("child"));
    assert_eq!(c.stops("reader"), None);
}

#[test]
#[ignore = "requires paired Node executables"]
fn what_was_broken_and_repaired_meanwhile_is_no_news_of_the_first_edit() {
    let c = Case::readers(Harness::ClaudeCode, BLOCKS);
    c.starts("child");
    c.ran("broken", true);
    assert_eq!(c.reads("child"), None);
    c.ran("repaired", false);
    assert_eq!(c.reads("child"), None);
    assert_eq!(c.before("child", "Write"), None);
    let text = c.after("child", true).unwrap_or_default();
    assert!(!text.contains("FAIL"), "{text}");
}

/// Only the disk shows it. The hook of that call says so, or the next one.
#[test]
#[ignore = "requires paired Node executables"]
fn a_change_through_the_shell_counts_and_a_look_does_not() {
    let c = Case::readers(Harness::ClaudeCode, BLOCKS);
    c.starts("child");
    c.starts("looks");
    assert_eq!(c.before("looks", "Bash"), None);
    assert_eq!(c.after("looks", true), None);
    std::thread::sleep(Duration::from_millis(2100));
    assert_eq!(c.before("child", "Bash"), None);
    c.writes("broken by a command", true);
    let first = c.after("child", true);
    c.settled(true);
    failure(
        first
            .filter(|t| t.contains("FAIL"))
            .or_else(|| c.reads("child")),
    );
    assert_eq!(c.reads("looks"), None);
    assert_eq!(c.before("looks", "Bash"), None);
    assert_eq!(c.after("looks", true), None);
    assert_eq!(c.stops("looks"), None);
}

/// Its last call wrote, and no hook came between that and the end.
#[test]
#[ignore = "requires paired Node executables"]
fn a_subagent_that_ends_right_after_a_change_through_the_shell_is_held() {
    let c = Case::readers(Harness::ClaudeCode, REQUIRED);
    c.starts("child");
    assert_eq!(c.before("child", "Bash"), None);
    c.writes("broken by a command", true);
    c.after("child", true);
    let text = c.stops("child").expect("the required group");
    assert!(text.contains("sq run suite --wait"), "{text}");
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_subagent_that_goes_on_is_what_it_was() {
    let c = Case::readers(Harness::ClaudeCode, BLOCKS);
    for agent in ["reader", "editor"] {
        c.starts(agent);
    }
    c.before("editor", "Edit");
    c.after("editor", true);
    for agent in ["reader", "editor"] {
        assert_eq!(c.stops(agent), None);
        c.starts(agent);
    }
    c.ran("broken", true);
    assert_eq!(c.reads("reader"), None);
    failure(c.reads("editor"));
    assert_eq!(c.stops("reader"), None);
}

/// A command that it left running writes after its end, and it comes back.
#[test]
#[ignore = "requires paired Node executables"]
fn a_change_of_its_last_command_after_its_end_counts() {
    for (who, start) in [
        (Harness::ClaudeCode, true),
        (Harness::ClaudeCode, false),
        (Harness::Codex, true),
        (Harness::Codex, false),
    ] {
        let c = Case::readers(who, BLOCKS);
        c.starts("child");
        c.starts("looks");
        assert_eq!(c.before("looks", "Bash"), None);
        assert_eq!(c.after("looks", true), None);
        std::thread::sleep(Duration::from_millis(2100));
        assert_eq!(c.before("child", "Bash"), None);
        assert_eq!(c.after("child", true), None);
        let ended = Instant::now();
        for agent in ["child", "looks"] {
            assert_eq!(c.stops(agent), None);
        }
        // Later than a hook waits for it, within the 2 s in which it counts.
        std::thread::sleep(Duration::from_millis(1100).saturating_sub(ended.elapsed()));
        c.ran("broken by the command", true);
        for agent in ["child", "looks"] {
            // The message at its return, or that of its next call, names it.
            let told = start.then(|| c.starts(agent));
            failure(told.or_else(|| c.reads(agent)));
            assert_eq!(c.reads(agent), None);
        }
        held(c.stops("child"));
        assert_eq!(c.stops("looks"), None);
    }
}

/// Nobody knows when a command in the background writes.
#[test]
#[ignore = "requires paired Node executables"]
fn a_command_in_the_background_ends_the_silence() {
    let c = Case::readers(Harness::ClaudeCode, BLOCKS);
    c.starts("child");
    assert_eq!(c.calls("child", "Bash", true), None);
    assert_eq!(c.after("child", true), None);
    std::thread::sleep(Duration::from_millis(2500));
    c.ran("broken by the command", true);
    failure(c.reads("child"));
    held(c.stops("child"));
}

/// Codex names no tool after a call, so each one is looked at like a command.
#[test]
#[ignore = "requires paired Node executables"]
fn the_same_holds_in_codex() {
    let c = Case::readers(Harness::Codex, BLOCKS);
    for agent in ["reader", "editor"] {
        c.starts(agent);
    }
    c.ran("broken", true);
    std::thread::sleep(Duration::from_millis(100));
    for _ in 0..2 {
        assert_eq!(c.before("reader", "Bash"), None);
        assert_eq!(c.after("reader", true), None);
    }
    let told = [c.before("editor", "apply_patch"), c.after("editor", true)];
    failure(told.into_iter().flatten().next());
    assert_eq!(c.stops("reader"), None);
    failure(c.reads("main"));
}

#[path = "readers/progress.rs"]
mod progress;
