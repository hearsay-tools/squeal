//! 032-1066: a Stop beside tests that run. Results came in between its reads, so
//! it was refused until its time was up. `y` runs here all the time, and each
//! comparison with the engine finds that another worktree saved a result.
use super::*;
use crate::hook_read::BEFORE_END;
use crate::registration::evidence::{Evidence, File};
use std::cell::Cell;

const RED: &str = "test('red',()=>{throw Error('fail')});";
/// Runs until the test makes `go` in its temporary directory, and then fails.
const SLOW: &str = r#"import test from 'node:test';
import {existsSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {setTimeout} from 'node:timers/promises';
test('late',async()=>{
 const end=Date.now()+20000;
 while(!existsSync(tmpdir()+'/go')&&Date.now()<end)await setTimeout(10);
 throw Error('late');
});"#;

/// `x` has failed and the session has not heard it. `y` runs. With `required`,
/// `x` is of a group that the end of a turn needs, and has not run.
fn running(who: Harness, config: &str, required: bool) -> Rc<Bed> {
    let config = format!(r#"{config}"complexity":{{"enabled":false}}"#);
    let c = Case::configure(who, &config, &format!("{DEP}{RED}"), |s| {
        fs::create_dir(s.root.join("lib")).unwrap();
        fs::write(s.root.join("lib/dep.mjs"), "export default 1;").unwrap();
    });
    let h = c.handle();
    h.evidence(end()).unwrap();
    c.open("main");
    if who != Harness::Pi
        && let Reply::Answer {
            report: Some(start),
            ..
        } = c.request(stop("main", Event::PostToolBatch { edited: false }))
    {
        c.vote("main", start, true);
    }
    let seen = |ready: &dyn Fn(&Evidence) -> bool| {
        wait(|| h.hook_status(end()).is_ok_and(|e| ready(&e)));
    };
    let file = |e: &Evidence, path: &str| e.files.iter().position(|f| f.path == path);
    if !required {
        // The new failure runs once more (032-904).
        fs::write(
            c.f.settings.root.join("x.test.mjs"),
            format!("{DEP}{RED}//"),
        )
        .unwrap();
        wait(|| {
            h.last()
                .is_ok_and(|o| o.notifications > 0 && !o.running && !o.pending)
        });
        seen(&|e| !e.looks_again && !e.files.is_empty());
    }
    fs::write(c.f.settings.root.join("y.test.mjs"), SLOW).unwrap();
    seen(&|e| {
        let y = file(e, "y.test.mjs").map(|i| &e.files[i]);
        let running = |f: &File| matches!(f.phase, Some(squeal_scheduler::Phase::Running(_)));
        e.no_edit && y.is_some_and(running)
    });
    let busy = c.f.settings.root.join("unused");
    Rc::new(Bed { c, busy })
}
/// The session has nothing to hear.
fn told(who: Harness) -> Rc<Bed> {
    let b = running(who, "", false);
    b.told(true);
    b
}

impl Bed {
    fn end_slow(&self) {
        fs::write(self.c.handle().temp().join("go"), "").unwrap();
    }
    fn result_elsewhere(&self) {
        self.store(
            "INSERT INTO meta VALUES('dev.inventory.growth','1')
             ON CONFLICT(key) DO UPDATE SET value=CAST(value AS INTEGER)+1",
        );
    }
    fn ended_at(&self) -> Option<i64> {
        self.c.turn("main").unwrap().0.idle?.revision
    }
}

/// `f` before each comparison of the Stop, with its number.
fn at_each(b: &Rc<Bed>, f: impl Fn(&Bed, usize) + 'static) -> Rc<Cell<usize>> {
    fn next(n: usize, seen: Rc<Cell<usize>>, f: Rc<dyn Fn(usize)>) {
        BEFORE_CONFIRM.set(Some(Box::new(move || {
            seen.set(n);
            f(n);
            next(n + 1, seen, f);
        })));
    }
    let (seen, b) = (Rc::new(Cell::new(0)), b.clone());
    next(1, seen.clone(), Rc::new(move |n| f(&b, n)));
    seen
}

fn ends(reply: &Result<Reply, Refusal>) -> bool {
    reply.as_ref().is_ok_and(silent)
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_stop_with_nothing_to_tell_ends_at_the_first_refusal() {
    for who in [Harness::ClaudeCode, Harness::Codex, Harness::Pi] {
        let b = told(who);
        let seen = at_each(&b, |b, _| b.result_elsewhere());
        let reply = b.stop();
        BEFORE_CONFIRM.take();
        assert!(ends(&reply));
        assert_eq!(seen.get(), 1);
        // The waiter has what still runs.
        let idle = b.c.turn("main").unwrap().0.idle.unwrap();
        assert_eq!(idle.files.len(), 1);
        b.end_slow();
    }
}

/// Before the Stop.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_that_is_recorded_before_it_is_told_first() {
    for who in [Harness::ClaudeCode, Harness::Codex, Harness::Pi] {
        let b = running(who, "", false);
        let seen = at_each(&b, |b, _| b.result_elsewhere());
        let text = b.told(true);
        BEFORE_CONFIRM.take();
        assert!(text.contains("red"), "{text}");
        assert_eq!(seen.get(), 1);
        // It decided nothing.
        assert_eq!(b.ended_at(), None);
        b.end_slow();
    }
}

/// Between the look for failures and the write of the end.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_that_is_recorded_before_the_end_is_written_is_told() {
    let b = told(Harness::ClaudeCode);
    at_each(&b, |b, _| b.result_elsewhere());
    let late = b.clone();
    BEFORE_END.set(Some(Box::new(move || {
        // As new to this session as one that was recorded now.
        late.store("DELETE FROM consumer_views");
    })));
    let text = b.told(true);
    BEFORE_CONFIRM.take();
    assert!(BEFORE_END.take().is_none());
    assert!(text.contains("red"), "{text}");
    b.end_slow();
}

/// The run itself ends there, with a failure.
#[test]
#[ignore = "requires paired Node executables"]
fn a_run_that_fails_before_the_end_is_written_is_told() {
    let b = told(Harness::ClaudeCode);
    at_each(&b, |b, n| {
        if n == 1 {
            b.result_elsewhere();
        }
    });
    let late = b.clone();
    BEFORE_END.set(Some(Box::new(move || {
        let h = late.c.handle();
        let before = h.last().unwrap().notifications;
        late.end_slow();
        wait(|| h.last().is_ok_and(|o| o.notifications > before));
    })));
    let reply = b.stop();
    BEFORE_CONFIRM.take();
    assert!(BEFORE_END.take().is_none());
    // On a slow host the Stop can have no time left. Then it ends no turn, and
    // its waiter or the next hook tells it.
    match reply {
        Ok(reply) if silent(&reply) => panic!("ended without the failure"),
        Ok(reply) => assert!(format!("{:?}", reply.encode()).contains("late")),
        Err(_) => assert_eq!(b.ended_at(), None),
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_required_group_that_has_not_run_still_holds_the_turn() {
    let group =
        r#""checks":[{"name":"suite","runner":"nodeTest","tests":["**/x.test.mjs"],"at":"stop"}],"#;
    let b = running(Harness::Codex, group, true);
    at_each(&b, |b, n| {
        if n <= 2 {
            b.result_elsewhere();
        }
    });
    let reply = b.c.request(policy::delayed(false));
    BEFORE_CONFIRM.take();
    let (text, _) = policy::block(reply);
    assert!(text.contains("suite"), "{text}");
    assert_eq!(b.ended_at(), None);
    b.end_slow();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_known_failure_that_blocks_still_blocks() {
    let config = r#""stop":{"blockOnKnownFailures":true},"#;
    let b = running(Harness::ClaudeCode, config, false);
    // The next tool call tells it, and pays no block.
    let Reply::Answer {
        report: Some(id), ..
    } = b.next_hook()
    else {
        panic!("expected the failure")
    };
    b.c.vote("main", id, true);
    at_each(&b, |b, n| {
        if n <= 2 {
            b.result_elsewhere();
        }
    });
    let reply = b.stop();
    BEFORE_CONFIRM.take();
    let (text, _) = policy::block(reply.unwrap());
    assert!(text.contains("blockOnKnownFailures"), "{text}");
    assert_eq!(b.ended_at(), None);
    b.end_slow();
}

/// The end of one session says nothing for another.
#[test]
#[ignore = "requires paired Node executables"]
fn another_session_still_hears_its_failure() {
    let b = running(Harness::ClaudeCode, "", false);
    // `other` is another consumer of the same worktree.
    b.c.open("other");
    b.told(true);
    at_each(&b, |b, _| b.result_elsewhere());
    let first = b.stop();
    BEFORE_CONFIRM.take();
    assert!(ends(&first));
    let reply =
        b.c.request(stop("other", Event::PostToolBatch { edited: false }));
    assert!(format!("{:?}", reply.encode()).contains("red"));
    b.end_slow();
}

/// A child does not leave on evidence that moved.
#[test]
#[ignore = "requires paired Node executables"]
fn a_subagent_does_not_end_early() {
    let b = told(Harness::ClaudeCode);
    b.c.editor("child");
    let seen = at_each(&b, |b, _| b.result_elsewhere());
    let event = Event::SubagentStop {
        active: false,
        fork: false,
    };
    let mut hook = stop("child", event);
    hook.harness = b.c.who;
    let reply = call(&b.c.f, &b.c.id, hook);
    BEFORE_CONFIRM.take();
    assert!(seen.get() > 1, "{}", seen.get());
    assert!(!ends(&reply));
    assert!(b.c.turn("child").is_some());
    b.end_slow();
}

/// An edit that the engine takes in is no result: it has withdrawn the keys, and
/// a failure that was recorded meanwhile cannot be seen. No silence follows.
#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_that_hides_a_failure_ends_no_turn() {
    let b = told(Harness::ClaudeCode);
    at_each(&b, |b, n| {
        if n > 1 {
            return;
        }
        let old = b.c.handle().hook_status(end()).unwrap().revision;
        let dep = b.c.f.settings.root.join("lib/dep.mjs");
        fs::write(dep, "export default 2;").unwrap();
        wait(|| {
            let e = b.c.handle().hook_status(end());
            e.is_ok_and(|e| !e.no_edit || e.revision > old)
        });
        b.store(
            "UPDATE main.test_file_keys SET key=NULL;
             DELETE FROM consumer_views",
        );
    });
    let reply = b.stop();
    BEFORE_CONFIRM.take();
    assert!(!ends(&reply), "ended at {:?}", b.ended_at());
    b.end_slow();
}
