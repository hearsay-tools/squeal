//! 032-584: a message about some test files beside other work of the same
//! worktree. The seam is the moment before the hook's last comparison.
use super::settling::tree::*;
use super::*;
use crate::registration::BEFORE_CONFIRM;
use std::{cell::Cell, rc::Rc, sync::mpsc};

const A: &str = "a.test.mjs";
const B: &str = "b.test.mjs";
/// The header names edited files too.
const ENTRY_A: &str = "[app] a.test.mjs";
const ENTRY_B: &str = "[app] b.test.mjs";

/// Counts the last comparisons, and runs `f` before the first.
fn before_the_first(f: Option<Box<dyn FnOnce()>>, looks: Rc<Cell<usize>>) {
    BEFORE_CONFIRM.set(Some(Box::new(move || {
        looks.set(looks.get() + 1);
        if let Some(f) = f {
            f();
        }
        before_the_first(None, looks);
    })));
}

/// One batch, with `during` between its read and its last comparison, and the
/// number of these comparisons.
pub(super) fn beside(
    f: &Fixture,
    t: &Tree,
    during: impl FnOnce(),
) -> (Result<Option<String>, Refusal>, usize) {
    beside_at(f, t, false, during)
}

/// `quiet`: between the read and the write of a hook that asks the store alone.
pub(super) fn beside_at(
    f: &Fixture,
    t: &Tree,
    quiet: bool,
    during: impl FnOnce(),
) -> (Result<Option<String>, Refusal>, usize) {
    thread::scope(|scope| {
        let (reached, reaches) = mpsc::channel();
        let (go, gone) = mpsc::channel();
        let hook = scope.spawn(move || {
            let looks = Rc::new(Cell::new(0));
            let wait = move || {
                reached.send(()).unwrap();
                gone.recv().unwrap();
            };
            let mut wait: Option<Box<dyn FnOnce()>> = Some(Box::new(wait));
            if quiet {
                crate::hook_read::AFTER_QUIET.set(wait.take());
            }
            before_the_first(wait, looks.clone());
            let news = t.held_batch(f);
            BEFORE_CONFIRM.take();
            (news, looks.get())
        });
        reaches.recv().unwrap();
        during();
        go.send(()).unwrap();
        hook.join().unwrap()
    })
}

/// `names` fail or pass from here on, and have run so.
pub(super) fn all(f: &Fixture, t: &Tree, names: &[&str], fail: bool, text: &str) {
    fails(t, if fail { names } else { &[] });
    for name in names {
        fs::write(t.root.join(name), format!("{PASS}// {text}")).unwrap();
    }
    let changed = |v: &Value| {
        let rows = v["files"].as_array().unwrap();
        let row = |name| rows.iter().find(|r| r["path"] == name).unwrap();
        names.iter().all(|name| {
            let r = row(*name);
            r["current"].as_bool() == Some(true) && r["known"]["fail"] == i64::from(fail)
        })
    };
    wait(|| changed(&t.status(f)));
}

pub(super) fn fails(t: &Tree, names: &[&str]) {
    fs::write(t.home.join("fails"), names.join("\n")).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_first_result_of_another_file_costs_no_second_read() {
    let (f, t) = start(peer_config());
    t.edit(&f, A, "broken", "fail");
    let (news, looks) = beside(&f, &t, || {
        t.request(&f, B);
        t.settled(&f, B, "pass");
    });
    told(news, FAILED, A);
    assert_eq!(looks, 1);
    t.silent(&f);
    t.edit(&f, A, "repaired", "pass");
    let (news, looks) = beside(&f, &t, || {
        t.request(&f, "c.test.mjs");
        t.settled(&f, "c.test.mjs", "pass");
    });
    told(news, FIXED, A);
    assert_eq!(looks, 1);
    t.silent(&f);
}

/// A new failure elsewhere is news of the next hook.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_that_ends_beside_the_message_is_told_by_the_next_hook() {
    let (f, t) = start(peer_config());
    all(&f, &t, &[B], false, "listed");
    t.silent(&f);
    t.edit(&f, A, "broken", "fail");
    let (news, looks) = beside(&f, &t, || {
        fails(&t, &[A, B]);
        t.force(&f, B);
        t.settled(&f, B, "fail");
    });
    assert!(!told(news, FAILED, A).contains(ENTRY_B));
    assert_eq!(looks, 1);
    assert!(!told(t.batch(&f), FAILED, ENTRY_B).contains(ENTRY_A));
    t.silent(&f);
}

/// Its own result is another one now, at the same key and revision.
#[test]
#[ignore = "requires paired Node executables"]
fn a_message_whose_only_file_ran_again_is_not_told() {
    let (f, t) = start(peer_config());
    t.edit(&f, A, "broken", "fail");
    let (news, _) = beside(&f, &t, || {
        fails(&t, &[]);
        t.force(&f, A);
        t.settled(&f, A, "pass");
    });
    assert!(!news.ok().flatten().is_some_and(|s| s.contains(FAILED)));
    t.silent(&f);
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_beside_the_message_withholds_the_old_pass() {
    let (f, t) = start(peer_config());
    t.edit(&f, A, "broken", "fail");
    told(t.batch(&f), FAILED, A);
    t.edit(&f, A, "repaired", "pass");
    // Nothing has seen this edit when the hook compares.
    let (news, _) = beside(&f, &t, || {
        fails(&t, &[A]);
        fs::write(t.root.join(A), format!("{PASS}// broken again")).unwrap();
    });
    assert!(!news.ok().flatten().is_some_and(|s| s.contains(FIXED)));
    t.settled(&f, A, "fail");
    // The pass was never told, and it is over.
    if let Some(text) = t.batch(&f).unwrap() {
        assert!(!text.contains(FIXED), "{text}");
    }
    t.silent(&f);
}

/// The other files do not wait for the one that moves.
#[test]
#[ignore = "requires paired Node executables"]
fn a_file_that_moves_is_left_for_the_next_hook() {
    let (f, t) = start(peer_config());
    all(&f, &t, &[A, B], false, "listed");
    t.silent(&f);
    all(&f, &t, &[A, B], true, "broken");
    let text = told(t.batch(&f), FAILED, A);
    assert!(text.contains(ENTRY_B), "{text}");
    all(&f, &t, &[A, B], false, "repaired");
    let (news, looks) = beside(&f, &t, || {
        fails(&t, &[B]);
        t.force(&f, B);
        t.settled(&f, B, "fail");
    });
    assert!(!told(news, FIXED, A).contains(ENTRY_B));
    assert_eq!(looks, 1);
    // It passed in between, and nobody was told (032-576).
    assert!(!told(t.batch(&f), FAILED, ENTRY_B).contains(ENTRY_A));
    t.silent(&f);
}

/// One test file in two projects is two files.
#[test]
#[ignore = "requires paired Node executables"]
fn the_same_path_in_another_project_is_another_file() {
    let (f, t) = start_in(peer_config(), &["app", "other"]);
    let ran = |project: &str, fail: i64| {
        wait(|| {
            let v = t.status(&f);
            let rows = v["files"].as_array().unwrap();
            v["observation"]["running"].as_bool() == Some(false)
                && looked_again(&v)
                && v["observation"]["ready"].as_bool() == Some(true)
                && (rows.iter())
                    .filter(|r| r["path"] == A && r["project"] == project)
                    .any(|r| r["current"].as_bool() == Some(true) && r["known"]["fail"] == fail)
        });
    };
    t.edit(&f, A, "broken", "fail");
    ran("other", 1);
    let both = told(t.batch(&f), FAILED, A);
    assert!(both.contains("other"), "{both}");
    t.edit(&f, A, "repaired", "pass");
    ran("other", 0);
    let (news, looks) = beside(&f, &t, || {
        fails(&t, &[A]);
        t.force_in(&f, "other", A);
        ran("other", 1);
    });
    let text = told(news, FIXED, A);
    assert!(!text.contains("other"), "{text}");
    assert_eq!(looks, 1);
    let text = told(t.batch(&f), FAILED, A);
    assert!(text.contains("other"), "{text}");
    t.silent(&f);
}

/// It ends in silence, not with a second read, and nothing counts as told.
#[test]
#[ignore = "requires paired Node executables"]
fn what_comes_beside_a_hook_without_news_is_told_after_it() {
    for (at_stop, quiet) in [(false, true), (true, true), (false, false), (true, false)] {
        let (f, t) = start(peer_config());
        all(&f, &t, &[B], false, "listed");
        t.silent(&f);
        if !quiet {
            unmarked(&f);
        }
        let (news, looks) = beside_at(&f, &t, quiet, || {
            fails(&t, &[B]);
            t.force(&f, B);
            t.settled(&f, B, "fail");
        });
        assert_eq!((news, looks), (Ok(None), usize::from(!quiet)));
        if at_stop {
            let text = stop(&f, &t).expect("a Stop with a failure");
            assert!(text.contains("b.test.mjs"), "{text}");
        } else {
            told(t.batch(&f), FAILED, ENTRY_B);
        }
        t.silent(&f);
    }
}

pub(super) fn stop(f: &Fixture, t: &Tree) -> Option<String> {
    let at_end = Event::Stop {
        active: false,
        guarded: false,
    };
    let mut hook = event(Harness::ClaudeCode, "main", None, at_end);
    hook.session = t.session.as_str().into();
    let Reply::Answer { answer, report, .. } = t.hook(f, &hook).unwrap() else {
        panic!("expected an answer")
    };
    if let Some(report) = report {
        t.accept(f, &hook, report);
    }
    match answer {
        Answer::Context(text) | Answer::Block(text) | Answer::Continue(text) => {
            Some(text.as_str().unwrap().into())
        }
        _ => None,
    }
}

/// A tool call after a Stop, without a prompt between them, begins a turn. The hook that has
/// nothing to tell says so in the store also when a publication came beside its read.
#[test]
#[ignore = "requires paired Node executables"]
fn a_hook_without_news_begins_its_turn_beside_a_publication() {
    for quiet in [true, false] {
        let (f, t) = start(peer_config());
        all(&f, &t, &[B], false, "listed");
        t.silent(&f);
        assert_eq!(stop(&f, &t), None);
        let turn = || {
            writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
                let c = main_of(&f, &t).resolve(tx)?.unwrap();
                let idle = c.turn(tx)?.idle.is_some();
                Ok((idle, c.turn_stamp(tx)?.stamp(None).turn))
            })
            .unwrap()
        };
        let (idle, ended) = turn();
        assert!(idle);
        if !quiet {
            unmarked(&f);
        }
        let (news, looks) = beside_at(&f, &t, quiet, || {
            fails(&t, &[B]);
            t.force(&f, B);
            t.settled(&f, B, "fail");
        });
        assert_eq!((news, looks), (Ok(None), usize::from(!quiet)));
        assert_eq!(turn(), (false, ended + 1), "quiet: {quiet}");
        told(t.batch(&f), FAILED, ENTRY_B);
    }
}

fn main_of(f: &Fixture, t: &Tree) -> Key {
    let id = squeal_store::layout::worktree_id_of_real_path(f.settings.root.to_str().unwrap());
    Key::new(&id, &t.session, "main").unwrap()
}

fn unmarked(f: &Fixture) {
    // Without marks the store alone cannot say that there is nothing.
    let job = Job::journal("w", Priority::Edit, |tx, _| {
        let sql = "DELETE FROM meta WHERE key GLOB 'view-mark:*'";
        Ok((tx.execute(sql, [])?, writer::Effect::Unknown))
    });
    let writer = f.writers.as_ref().unwrap().writer(StoreKind::Main);
    let done = writer.submit(job).unwrap().wait_until(end());
    assert!(matches!(done, writer::Completion::Committed(1)));
}

/// The row has an older revision than the read (032-1233). A Stop looks at the
/// rows of the whole worktree, a tool hook at those of its news.
#[test]
#[ignore = "requires paired Node executables"]
fn a_result_is_told_whose_row_a_later_list_left() {
    for at_stop in [false, true] {
        let (f, t) = start(peer_config());
        t.edit(&f, A, "broken", "fail");
        super::left(&f, A);
        if at_stop {
            let text = stop(&f, &t).expect("a Stop with a failure");
            assert!(text.contains(A), "{text}");
        } else {
            told(t.batch(&f), FAILED, ENTRY_A);
        }
        t.silent(&f);
        t.edit(&f, A, "repaired", "pass");
        super::left(&f, A);
        told(t.batch(&f), FIXED, ENTRY_A);
        t.silent(&f);
    }
}
