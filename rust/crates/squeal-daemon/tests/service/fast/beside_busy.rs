//! 032-1059: a turn ends while the engine takes an edit in, and gives no answer
//! in time. The Stop was silent of a failure that was recorded all the time.
//! The target's configured git holds the engine's thread.
use super::*;
use crate::hook_read::BEFORE_FRESH;
use crate::registration::BEFORE_CONFIRM;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::rc::Rc;

#[path = "beside_busy/arriving.rs"]
mod arriving;
#[path = "beside_busy/one_look.rs"]
mod one_look;
#[path = "beside_busy/withdrawn.rs"]
mod withdrawn;

const GIT: &str = r#"#!/bin/sh
while [ -e "$0.busy" ]; do /bin/sleep 0.01; done
exec /usr/bin/git "$@"
"#;
const DEP: &str = "import './lib/dep.mjs';import test from 'node:test';";
const UNCONFIRMED: &str = "workspace not confirmed.";
/// Of the hook, with the way of its answer and of its vote.
const BUDGET: Duration = Duration::from_millis(1800);

struct Bed {
    c: Case,
    busy: PathBuf,
}

/// `x` has run to `body`, which the session has not heard. The engine still
/// answers.
fn bed(who: Harness, config: &str, body: &str) -> Bed {
    // Its first count is news of its own.
    let config = format!(r#"{config},"complexity":{{"enabled":false}}"#);
    let c = Case::configure(who, &config, &format!("{DEP}{body}"), |s| {
        s.git = s.root.parent().unwrap().join("git");
        fs::write(&s.git, GIT).unwrap();
        fs::set_permissions(&s.git, fs::Permissions::from_mode(0o700)).unwrap();
        fs::create_dir(s.root.join("lib")).unwrap();
        fs::write(s.root.join("lib/dep.mjs"), "export default 1;").unwrap();
    });
    c.handle().evidence(end()).unwrap();
    c.open("main");
    if who != Harness::Pi
        && let Reply::Answer {
            report: Some(start),
            ..
        } = c.request(stop("main", Event::PostToolBatch { edited: false }))
    {
        c.vote("main", start, true);
    }
    c.fail();
    let h = c.handle();
    // A new failure has run once more (032-904).
    wait(|| {
        h.hook_status(end())
            .is_ok_and(|e| !e.looks_again && !e.files.is_empty())
    });
    let busy = PathBuf::from(format!("{}.busy", c.f.settings.git.display()));
    Bed { c, busy }
}

fn red(who: Harness) -> Bed {
    bed(who, REQUIRED, "test('red',()=>{throw Error('fail')});")
}

impl Bed {
    fn hold(&self) {
        fs::write(&self.busy, "").unwrap();
    }
    fn free(&self) {
        fs::remove_file(&self.busy).unwrap();
    }
    fn stop(&self) -> Result<Reply, Refusal> {
        let event = match self.c.who {
            Harness::Pi => Event::Settle,
            _ => Event::Stop {
                active: false,
                guarded: false,
            },
        };
        let mut hook = stop("main", event);
        hook.harness = self.c.who;
        let began = Instant::now();
        let reply = call(&self.c.f, &self.c.id, hook);
        if matches!(reply, Ok(Reply::Answer { .. } | Reply::PiAnswer { .. })) {
            assert!(began.elapsed() < BUDGET, "{:?}", began.elapsed());
        }
        reply
    }
    /// What the Stop tells, and whether its host keeps the vote.
    fn told(&self, accepted: bool) -> String {
        let reply = self.stop().expect("the recorded failure");
        let (Reply::Answer { report, answer, .. } | Reply::PiAnswer { report, answer, .. }) = reply
        else {
            panic!("expected an answer")
        };
        let text = match (self.c.who, answer) {
            (Harness::ClaudeCode, Answer::Context(text))
            | (Harness::Codex, Answer::Block(text))
            | (Harness::Pi, Answer::Report(Some(text))) => text,
            _ => panic!("another answer"),
        };
        self.c.vote("main", report.expect("a vote"), accepted);
        text.as_str().unwrap().into()
    }
    fn told_live(&self) {
        let text = self.told(true);
        assert!(!text.contains(UNCONFIRMED), "{text}");
    }
    /// It ends as before this row.
    fn untold(&self) {
        assert!(self.stop().is_err());
    }
    fn next_hook(&self) -> Reply {
        self.c
            .request(stop("main", Event::PostToolBatch { edited: false }))
    }
    fn store(&self, sql: &'static str) {
        let job = writer::Job::new("engine", writer::Priority::Edit, move |tx| {
            tx.execute_batch(sql)
        });
        let done = self.c.f.service.writers[0].submit(job).unwrap();
        assert!(matches!(
            done.wait_until(end()),
            writer::Completion::Committed(())
        ));
    }
}

fn silent(reply: &Reply) -> bool {
    matches!(
        reply,
        Reply::Answer { report: None, .. } | Reply::PiAnswer { report: None, .. }
    )
}

/// Once: not by a second Stop, by the next hook or with an engine again.
#[test]
#[ignore = "requires paired Node executables"]
fn a_stop_beside_a_busy_engine_tells_the_recorded_failure_once() {
    for who in [Harness::ClaudeCode, Harness::Codex, Harness::Pi] {
        let b = red(who);
        b.hold();
        // A message that the host did not take is told again.
        for accepted in [false, true] {
            let text = b.told(accepted);
            assert!(text.contains("red") && text.contains(UNCONFIRMED), "{text}");
            assert!(text.contains("Recorded at revision"), "{text}");
            // It counts nothing as run or not run.
            for claim in ["not run", "Known failures"] {
                assert!(!text.contains(claim), "{text}");
            }
        }
        // It decided nothing: no hold and no end.
        let (turn, _) = b.c.turn("main").unwrap();
        assert!(turn.idle.is_none() && turn.holds == 0);
        b.untold();
        b.free();
        b.c.handle().evidence(end()).unwrap();
        if who != Harness::Pi {
            let reply = b.next_hook();
            assert!(silent(&reply), "{:?}", reply.encode());
        }
        let reply = b.stop().unwrap();
        assert!(silent(&reply), "{:?}", reply.encode());
    }
}

/// The engine answers a first question, and then takes an edit in.
#[test]
#[ignore = "requires paired Node executables"]
fn an_engine_that_goes_quiet_during_the_stop_costs_no_failure() {
    let b = red(Harness::ClaudeCode);
    let busy = b.busy.clone();
    BEFORE_CONFIRM.set(Some(Box::new(move || fs::write(busy, "").unwrap())));
    let text = b.told(true);
    assert!(BEFORE_CONFIRM.take().is_none());
    assert!(text.contains("red") && text.contains(UNCONFIRMED), "{text}");
}

/// The first look of the Stop saw nothing to tell, and then the engine was busy
/// until the end.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_that_is_recorded_during_the_stop_is_told() {
    let b = Rc::new(red(Harness::Codex));
    b.told_live();
    let late = b.clone();
    BEFORE_FRESH.set(Some(Box::new(move || {
        BEFORE_FRESH.set(Some(Box::new(move || {
            late.hold();
            // As new to this session as one that was recorded now.
            late.store("DELETE FROM consumer_views");
        })));
    })));
    let text = b.told(true);
    assert!(BEFORE_FRESH.take().is_none());
    assert!(text.contains("red") && text.contains(UNCONFIRMED), "{text}");
}

/// The engine has not read any of these changes.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_from_before_an_edit_of_its_files_is_not_told() {
    let b = red(Harness::ClaudeCode);
    b.store("UPDATE test_files SET closure_paths=json_insert(closure_paths,'$[#]','lib/new.mjs');");
    b.hold();
    let root = &b.c.f.settings.root;
    for (file, text) in [
        ("lib/new.mjs", "export default 1;"),
        ("lib/dep.mjs", "export default 2;"),
        (
            "x.test.mjs",
            "import test from 'node:test';test('red',()=>{});",
        ),
    ] {
        fs::write(root.join(file), text).unwrap();
        b.untold();
        if file == "lib/new.mjs" {
            // An edit of another file is no edit of its files.
            fs::remove_file(root.join(file)).unwrap();
            fs::write(root.join("other.mjs"), text).unwrap();
            assert!(b.told(false).contains("red"));
        }
    }
}

/// The store has the edit of the file, and no key for it yet.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_without_a_key_of_now_is_not_told() {
    for sql in [
        "UPDATE main.test_file_keys SET key=NULL",
        "UPDATE main.test_file_keys SET pending='queued'",
        "UPDATE main.test_file_keys SET key='~'||key",
    ] {
        let b = red(Harness::ClaudeCode);
        b.hold();
        b.store(sql);
        b.untold();
    }
}

/// No recovery from a read that nobody confirmed, and no word without news.
#[test]
#[ignore = "requires paired Node executables"]
fn a_recorded_pass_changes_nothing() {
    let b = red(Harness::ClaudeCode);
    b.hold();
    b.told(true);
    b.free();
    let test = format!("{DEP}test('red',()=>{{}});");
    fs::write(b.c.f.settings.root.join("x.test.mjs"), test).unwrap();
    let h = b.c.handle();
    wait(|| {
        let _ = h.request_groups(&["suite"], end());
        h.hook_status(end()).is_ok_and(|e| {
            let run = e.files.first().and_then(|f| f.known.as_ref());
            run.is_some_and(|r| {
                let pass = squeal_engine::outcomes::Outcome::Pass;
                r.checks.iter().all(|c| c.outcome == pass)
            })
        })
    });
    b.hold();
    b.untold();
    b.free();
    h.evidence(end()).unwrap();
    let Reply::Answer {
        answer: Answer::Context(text),
        ..
    } = b.next_hook()
    else {
        panic!("the fix")
    };
    let text = text.as_str().unwrap();
    assert!(text.contains("FAIL -> PASS"), "{text}");
}

/// It keeps on blocking only on what an engine confirms.
#[test]
#[ignore = "requires paired Node executables"]
fn a_recorded_failure_alone_blocks_no_stop() {
    let config = format!(r#"{REQUIRED},"stop":{{"blockOnKnownFailures":true}}"#);
    let b = bed(
        Harness::ClaudeCode,
        &config,
        "test('red',()=>{throw Error('fail')});",
    );
    b.hold();
    b.told(true); // As context, not as a block.
    assert_eq!(b.c.turn("main").unwrap().0.holds, 0);
    b.free();
    b.c.handle().evidence(end()).unwrap();
    let (text, _) = policy::block(b.stop().unwrap());
    assert!(text.contains("blockOnKnownFailures"), "{text}");
}
