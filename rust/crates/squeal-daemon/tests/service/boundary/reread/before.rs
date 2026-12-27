//! 032-634: the hook before an edit tells a regression and nothing else. The
//! store says when there is none, so that hook asks no one else.
use super::*;
use crate::hook_read::AFTER_QUIET;

const FIRST: &str = "import test from 'node:test';test('new',()=>{throw Error('first')});";

fn edit(agent: &str) -> Hook {
    let tool = Event::Before {
        tool: "Edit".into(),
        command: None,
        cwd: "/".into(),
        stays: false,
    };
    event(Harness::ClaudeCode, agent, None, tool)
}

/// What is denied, with its report.
fn denied(reply: Reply) -> Option<(ReportId, String)> {
    match reply {
        Reply::Answer {
            report: Some(r),
            answer: Answer::Deny(text),
            ..
        } => Some((r, text.as_str().unwrap().into())),
        Reply::Answer {
            report: None,
            answer: Answer::Silent,
            ..
        } => None,
        _ => panic!("expected an answer to an edit"),
    }
}

/// Until then the hook before an edit has time for another read: it keeps 0.9 of
/// its 1.8 s, and 0.3 s for the vote.
const HAD_TIME: Duration = Duration::from_millis(280);

impl Pair {
    /// What the hook before an edit denies, and the git calls it made.
    fn before(&self, agent: &str) -> (Option<String>, usize) {
        let (hook, before) = (edit(agent), self.calls());
        let (reply, took) = self.run(&hook, &[], |_| ());
        let reply = reply.unwrap_or_else(|e| panic!("{e:?} after {took:?}"));
        let text = denied(reply).map(|(r, text)| {
            vote(&self.f, &self.id, &hook, r, true);
            text
        });
        (text, self.calls() - before)
    }

    /// What the first later hook with time denies. The edit waits, so a read of
    /// 0.3 s that the engine moved is not made again, and the edit goes through.
    fn later(&self) -> String {
        for _ in 0..5 {
            let (reply, took) = self.run(&edit("main"), &[], |_| ());
            assert!(took < BUDGET, "{took:?}");
            match reply {
                Ok(reply) => return heard(self, reply),
                Err(e) => assert!(
                    e == Refusal::Unavailable && took > HAD_TIME,
                    "{e:?} after {took:?}"
                ),
            }
        }
        panic!("no hook had time for a second read");
    }

    fn ask(&self, agent: &str, edited: bool) -> Option<String> {
        let hook = event(
            Harness::ClaudeCode,
            agent,
            None,
            Event::PostToolBatch { edited },
        );
        let reply = call(&self.f, &self.id, hook.clone()).unwrap();
        if let Reply::Answer {
            report: Some(r), ..
        } = &reply
        {
            vote(&self.f, &self.id, &hook, r.clone(), true);
        }
        news(reply)
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_without_a_regression_to_tell_looks_at_no_file_and_counts_nothing() {
    use crate::{context::STATUS_QUERIES, test_news::cache::BUILT};
    let p = Pair::new();
    // A fix is saved and not told. It is news after a tool, not before one.
    fixed(&p);
    assert_eq!(p.before("main"), (None, 0));
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
    assert_eq!(p.before("main"), (None, 0));
    STATUS_QUERIES.take();
    BUILT.take();
    assert!(denied(call(&p.f, &p.id, edit("main")).unwrap()).is_none());
    assert_eq!((STATUS_QUERIES.take(), BUILT.take()), (0, 0));
    // So is a test that never passed.
    run(&p.f, &p.id, FIRST);
    p.settled(&p.f.settings.root, &p.id);
    assert_eq!(p.before("main"), (None, 0));
    assert!(news(p.batch()).unwrap().contains("first"));
    p.silent();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_regression_is_told_before_an_edit_to_each_session_once() {
    let p = Pair::new();
    fixed(&p);
    lifecycle(
        &p.f,
        Harness::ClaudeCode,
        "child",
        Origin::InTurn { primed: false },
    );
    for agent in ["main", "child"] {
        while p.ask(agent, false).is_some() {}
    }
    // A state that has not run, as in `fixed` (032-655).
    run(&p.f, &p.id, &format!("{FAIL}// again"));
    for agent in ["main", "child"] {
        let (told, calls) = p.before(agent);
        assert!(told.unwrap().contains("denied this Edit call"));
        assert_eq!(calls, READ, "one read");
        assert_eq!(p.before(agent), (None, 0));
        assert_eq!(p.ask(agent, true), None);
    }
}

/// The failure lands after the store was asked and before the hook ends.
#[test]
#[ignore = "requires paired Node executables"]
fn a_regression_beside_the_question_is_told_by_the_next_hook() {
    for before in [true, false] {
        let p = Pair::new();
        fixed(&p);
        assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
        let landed = std::rc::Rc::new(std::cell::Cell::new(false));
        thread::scope(|scope| {
            let (reached, reaches) = mpsc::channel::<()>();
            let (go, gone) = mpsc::channel::<()>();
            let p = &p;
            let hook = scope.spawn(move || {
                AFTER_QUIET.set(Some(Box::new(move || {
                    reached.send(()).unwrap();
                    gone.recv().unwrap();
                })));
                denied(call(&p.f, &p.id, edit("main")).unwrap())
            });
            reaches.recv().unwrap();
            run(&p.f, &p.id, FAIL);
            landed.set(true);
            go.send(()).unwrap();
            assert!(hook.join().unwrap().is_none());
        });
        assert!(landed.get());
        let told = if before {
            p.before("main").0
        } else {
            p.ask("main", true)
        };
        assert!(told.unwrap().contains("PASS -> FAIL"));
        assert_eq!(p.before("main"), (None, 0));
        p.silent();
    }
}

fn before_each_comparison(reached: mpsc::Sender<()>, gone: mpsc::Receiver<()>) {
    BEFORE_CONFIRM.set(Some(Box::new(move || {
        reached.send(()).unwrap();
        gone.recv().unwrap();
        before_each_comparison(reached, gone);
    })));
}

/// The hook of an edit, with `during(n)` before the last comparison of read `n`.
fn beside(p: &Pair, during: impl Fn(usize)) -> Result<Reply, Refusal> {
    let (reached, reaches) = mpsc::channel::<()>();
    let (go, gone) = mpsc::channel::<()>();
    thread::scope(|scope| {
        let hook = scope.spawn(move || {
            before_each_comparison(reached, gone);
            let request = Request::Hook {
                registration: p.id.clone(),
                root: p.f.settings.root.clone(),
                hook: edit("main"),
            };
            // Not the time of a hook: a slow machine has none for a second read.
            let reply = p.f.service.dispatch(request, end());
            BEFORE_CONFIRM.take();
            reply.map(|v| Reply::decode(&v).unwrap())
        });
        for (i, ()) in reaches.into_iter().enumerate() {
            during(i);
            go.send(()).unwrap();
        }
        hook.join().unwrap()
    })
}

/// A session that has not heard of the regression.
fn unheard() -> Pair {
    let p = Pair::new();
    fixed(&p);
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
    run(&p.f, &p.id, FAIL);
    p
}

/// The denial of an edit, which the agent has now heard.
#[track_caller]
fn heard(p: &Pair, reply: Reply) -> String {
    let (report, text) = denied(reply).expect("the regression");
    vote(&p.f, &p.id, &edit("main"), report, true);
    text
}

/// 032-958: the engine publishes while the hook reads, as when the failed file
/// has run once more. Refused, the edit went through and nothing was said.
#[test]
#[ignore = "requires paired Node executables"]
fn publications_during_the_read_hide_no_regression_from_an_edit() {
    for n in [1, usize::MAX] {
        let p = unheard();
        // Its key leaves the target's and returns: each time a move.
        let publish = |i| p.publish(if i % 2 == 0 { i + 1 } else { 0 });
        let text = match beside(&p, |i| {
            if i < n {
                publish(i)
            }
        }) {
            Ok(reply) => heard(&p, reply),
            // No time is left for another read. The next hook has it.
            Err(_) if n > 1 => p.later(),
            Err(e) => panic!("{e:?} after one publication"),
        };
        assert!(text.contains("denied this Edit call"), "{text}");
        assert!(text.contains("PASS -> FAIL"), "{text}");
        assert_eq!(p.before("main"), (None, 0));
        p.silent();
    }
}

/// The last comparison refuses with Busy: the engine has not published what
/// moved. The same holds while the second run of a failed file starts or ends.
#[test]
#[ignore = "requires paired Node executables"]
fn a_write_during_the_read_hides_no_regression_from_an_edit() {
    let p = unheard();
    let file = p.f.settings.root.join("x.test.mjs");
    let reply = beside(&p, |i| {
        if i == 0 {
            fs::write(&file, format!("{FAIL}// later")).unwrap();
        }
    });
    let text = heard(&p, reply.unwrap_or_else(|e| panic!("{e:?} after a write")));
    assert!(text.contains("denied this Edit call"), "{text}");
    assert!(text.contains("PASS -> FAIL"), "{text}");
    assert_eq!(p.before("main").0, None);
}

/// Also when the engine has not published the last write and what is recorded
/// answers.
#[test]
#[ignore = "requires paired Node executables"]
fn a_pass_that_lands_during_the_read_holds_no_edit() {
    for write in [false, true] {
        let p = unheard();
        let file = p.f.settings.root.join("x.test.mjs");
        let reply = beside(&p, |i| {
            if i == 0 {
                run(&p.f, &p.id, PASS);
                if write {
                    fs::write(&file, format!("{PASS}// later")).unwrap();
                }
            }
        });
        let reply = reply.unwrap_or_else(|e| panic!("{e:?} after a pass, {write}"));
        assert!(denied(reply).is_none(), "{write}");
    }
}

/// An engine that cannot answer now holds no edit back.
#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_beside_a_long_look_at_the_disk_does_not_wait() {
    let p = Pair::new();
    fixed(&p);
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
    fs::write(p.file(".stuck"), "").unwrap();
    let reply = call(&p.f, &p.id, edit("main"));
    fs::remove_file(p.file(".stuck")).unwrap();
    assert!(denied(reply.unwrap()).is_none());
}

/// 032-630: it waited for that look with its whole time, and then told nothing.
#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_beside_a_long_look_at_the_disk_is_told_the_recorded_regression() {
    let p = Pair::new();
    fixed(&p);
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
    run(&p.f, &p.id, FAIL);
    fs::write(p.file(".stuck"), "").unwrap();
    let hook = edit("main");
    let (reply, took) = p.run(&hook, &[], |_| ());
    // The vote needs no engine either.
    let told = reply.map(|r| denied(r).map(|(r, text)| (vote(&p.f, &p.id, &hook, r, true), text)));
    let (again, _) = p.run(&hook, &[], |_| ());
    fs::remove_file(p.file(".stuck")).unwrap();
    let ((), text) = told.unwrap().expect("the recorded failure");
    assert!(text.contains("denied this Edit call"), "{text}");
    assert!(text.contains("PASS -> FAIL"), "{text}");
    assert!(text.contains("; workspace not confirmed."), "{text}");
    assert!(!text.contains("are current"), "{text}");
    assert!(took < BUDGET, "{took:?}");
    assert!(denied(again.unwrap()).is_none(), "told once");
    // That look goes on now, so its git calls are no count of this hook's.
    assert_eq!(p.before("main").0, None);
    p.silent();
}

/// What the hook did beside telling: it is contact, it resumes the turn of an
/// idle session and it ends the leave of a child. The debts stay.
#[test]
#[ignore = "requires paired Node executables"]
fn a_silent_edit_still_resumes_the_turn_and_counts_as_contact() {
    let p = Pair::new();
    fixed(&p);
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
    let root = p.f.settings.root.to_str().unwrap();
    let wt = squeal_store::layout::worktree_id_of_real_path(root);
    let key = Key::new(&wt, "s", "main").unwrap();
    let hook = edit("main");
    p.f.service
        .event(&p.f.settings.root, &p.id, &hook, end(), |ctx, _| {
            use hooks::drive::{Applied, immediate};
            let left = settlement::Action::Leaving(Some(hooks::now()?));
            assert_eq!(immediate(ctx, left, |_| Ok(true))?, Applied::Done);
            Ok(Miss)
        })
        .unwrap();
    p.sql(|tx| {
        tx.execute(
            "UPDATE consumers SET last_seen_at=1 WHERE agent_id='main'",
            [],
        )
    });
    let read = || {
        writer::snapshot(&p.f.service.scratch, StoreKind::Main, |tx| {
            let c = key.resolve(tx)?.unwrap();
            let seen: i64 = tx.query_row(
                "SELECT last_seen_at FROM consumers WHERE agent_id='main'",
                [],
                |r| r.get(0),
            )?;
            let leaves = c.read(tx, Slot::Leaving)?.stored().is_some();
            Ok((c.turn(tx)?.idle.is_some(), leaves, seen > 1))
        })
        .unwrap()
    };
    let idle = read().0;
    assert_eq!(read(), (idle, true, false));
    assert_eq!(p.before("main"), (None, 0));
    assert_eq!(read(), (false, false, true));
}
