//! 032-903: `pause`, `stop` and `slow.trigger: "idle"` wait until no session
//! of the worktree is in a turn, and start as soon as the last one ends it.
use super::known_beside::{lifecycle, starts};
use super::*;
use crate::writer::{Completion, Job, Priority};
use std::{cell::Cell, path::PathBuf, thread::sleep};

const COUNTS: &str = "import test from 'node:test';import fs from 'node:fs';\
    test('t',()=>fs.appendFileSync(new URL('../runs',import.meta.url),'x'));";
const PAUSE: &str = r#""checks":[{"name":"suite","runner":"nodeTest","at":"pause"}]"#;
const IDLE: &str = r#""slow":{"include":["**/x.test.mjs"],"trigger":"idle"}"#;

struct Group {
    c: Case,
    runs: PathBuf,
    edits: Cell<usize>,
}

impl Group {
    fn new(config: &str) -> Self {
        let c = Case::new(Harness::ClaudeCode, config, COUNTS);
        let runs = c.f.settings.root.parent().unwrap().join("runs");
        let edits = Cell::new(0);
        Self { c, runs, edits }
    }
    /// A session whose agent works.
    fn works(config: &str) -> Self {
        let g = Self::new(config);
        g.c.open("main");
        g.prompt("s");
        g
    }
    /// Writes a turn as the hooks of a prompt and of a Stop do.
    fn act(&self, session: &str, agent: &str, begins: bool) {
        let mut hook = prepare(agent, None);
        hook.session = session.into();
        let (f, id) = (&self.c.f, &self.c.id);
        wait(|| {
            let done = f
                .service
                .event(&f.settings.root, id, &hook, end(), |ctx, _| {
                    let (idle, at_revision) = (Default::default(), None);
                    let action = if begins {
                        settlement::Action::Prompt
                    } else {
                        settlement::Action::End { idle, at_revision }
                    };
                    let (consumer, pin) = ctx.pins.as_ref().unwrap();
                    let next = ctx
                        .book
                        .immediate(pin, consumer, action, end(), |_| Ok(true));
                    ctx.advance(next.unwrap())?;
                    Ok(Miss)
                });
            assert!(matches!(done, Ok(_) | Err(Refusal::Busy)));
            done.is_ok()
        });
    }
    fn prompt(&self, session: &str) {
        self.act(session, "main", true);
    }
    fn ends(&self, session: &str) {
        let generation = None;
        lifecycle(&self.c, session, Lifecycle::EndSession { generation });
    }
    fn edit(&self) {
        let handle = self.c.handle();
        let old = handle.last().unwrap().revision;
        self.edits.set(self.edits.get() + 1);
        let text = format!("{COUNTS}\n// {}\n", self.edits.get());
        fs::write(self.c.f.settings.root.join("x.test.mjs"), text).unwrap();
        wait(|| handle.last().is_ok_and(|o| o.ready && o.revision > old));
    }
    fn runs(&self) -> usize {
        fs::read(&self.runs).map_or(0, |all| all.len())
    }
    /// Long enough for a run of a free group, which starts within 0.6 s.
    fn stays(&self, runs: usize) {
        sleep(Duration::from_millis(1500));
        assert_eq!(self.runs(), runs);
    }
    /// Sooner than the next look, which comes after 15 s.
    fn soon(&self, runs: usize) {
        let by = Instant::now() + Duration::from_secs(8);
        while self.runs() < runs && Instant::now() < by {
            sleep(Duration::from_millis(20));
        }
        assert_eq!(self.runs(), runs);
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_group_of_a_pause_waits_for_the_end_of_the_turn() {
    for config in [PAUSE, REQUIRED, IDLE] {
        let g = Group::works(config);
        for _ in 0..3 {
            g.edit();
        }
        g.stays(0);
        g.ends("s");
        g.soon(1);
        g.stays(1);
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn the_other_moments_do_not_look_at_the_turn() {
    for (at, runs) in [("edit", 1), ("commit", 0), ("manual", 0)] {
        let config = PAUSE.replace("pause", at);
        let g = Group::works(&config);
        g.edit();
        g.soon(runs);
        g.ends("s");
        g.stays(runs);
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_silent_stop_starts_it_and_the_next_prompt_holds_it_again() {
    for config in [PAUSE, IDLE] {
        let g = Group::works(config);
        g.edit();
        g.stays(0);
        let mut reply = g.c.main(false);
        while let Reply::Pending { wait, .. } = reply {
            let mut poll = prepare("main", None);
            poll.action = Action::Poll(wait);
            reply = g.c.request(poll);
        }
        let Reply::Answer { answer, .. } = reply else {
            panic!("no answer")
        };
        assert!(matches!(answer, Answer::Silent));
        g.soon(1);
        g.prompt("s");
        g.edit();
        g.stays(1);
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn each_session_of_the_worktree_counts() {
    let g = Group::works(PAUSE);
    starts(&g.c, "other");
    g.edit();
    g.stays(0);
    g.prompt("other");
    g.ends("s");
    g.stays(0);
    g.ends("other");
    g.soon(1);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_subagent_that_still_works_holds_it_until_it_stops() {
    let g = Group::works(PAUSE);
    g.c.open("child");
    g.act("s", "child", true);
    g.edit();
    g.act("s", "main", false);
    g.stays(0);
    g.c.child(false, false);
    g.soon(1);
}

/// As the stable: a session that nobody heard for 12 h holds nothing back,
/// also before the cleaner removes it.
#[test]
#[ignore = "requires paired Node executables"]
fn a_session_that_was_not_heard_for_twelve_hours_does_not_count() {
    let g = Group::works(PAUSE);
    let job = Job::new("moments", Priority::Edit, |tx| {
        let old = "UPDATE consumers SET last_seen_at=?1, last_delivered_at=NULL";
        tx.execute(old, [hooks::now().unwrap() as i64 - 43_200_001])
    });
    let mut ticket = g.c.f.service.writers[0].submit(job).unwrap();
    wait(|| matches!(ticket.poll(), Some(Completion::Committed(1))));
    g.edit();
    g.soon(1);
}

#[test]
#[ignore = "requires paired Node executables"]
fn without_a_session_it_starts_after_an_edit() {
    for config in [PAUSE, REQUIRED, IDLE] {
        let g = Group::new(config);
        g.edit();
        g.soon(1);
    }
}
