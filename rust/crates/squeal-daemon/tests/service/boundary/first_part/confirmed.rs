//! 032-715: a result of a first part is current as soon as its run is saved,
//! though the rest is not listed yet. The hook asks the engine about the files
//! of its message, and only a yes for all of them makes a confirmed message.
use super::passes::ran;
use super::*;
use crate::hook_read::{AFTER_LOOK, BEFORE_QUESTION};
use std::sync::{Arc, Barrier};

/// Both labels, or neither: they come from the same answer.
#[track_caller]
fn confirmed(text: &str) -> bool {
    let unconfirmed = text.contains("; workspace not confirmed.");
    assert_eq!(text.contains("stale"), unconfirmed, "{text}");
    !unconfirmed
}

impl Repo {
    /// The news of the next hook, which the host drops.
    fn says(&self) -> String {
        self.says_in("s")
    }
    fn says_in(&self, session: &str) -> String {
        let mut hook = tool();
        hook.session = session.into();
        let Reply::Answer {
            report: Some(report),
            answer: Answer::Context(text),
            ..
        } = self.try_this(hook.clone()).unwrap()
        else {
            panic!("expected news")
        };
        vote(&self.f, &self.id, &hook, report, false);
        text.as_str().unwrap().into()
    }
    /// The git of the engine takes long, or hangs.
    fn git(&self, suffix: &str, on: bool) {
        let mut file = self.f.settings.git.clone().into_os_string();
        file.push(suffix);
        if on {
            fs::write(file, "").unwrap();
        } else {
            fs::remove_file(file).unwrap();
        }
    }
    /// What the next hook tells, and whether it asks the engine for it.
    fn asks(&self) -> (String, bool) {
        BEFORE_QUESTION.set(Some(Box::new(|| ())));
        let text = self.says();
        (text, BEFORE_QUESTION.take().is_none())
    }
    fn path(&self, name: &str) -> PathBuf {
        self.f.settings.root.join(name)
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn news_of_a_first_part_is_confirmed_while_the_rest_is_listed() {
    for (before, after, change) in [(PASS, FAIL, "PASS -> FAIL"), (FAIL, PASS, "FAIL -> PASS")] {
        let r = ran(before, after);
        let text = r.says();
        assert!(text.contains(change), "{text}");
        assert!(confirmed(&text), "{text}");
        assert!(r.listing());
        r.told("x.test.mjs", change);
        r.silent();
        // To every other reader the listing still goes on.
        assert_eq!(r.status()["observation"]["ready"].as_bool(), Some(false));
        r.list();
        r.silent();
    }
}

/// None of these is known to the engine when the hook asks it.
#[test]
#[ignore = "requires paired Node executables"]
fn news_of_a_first_part_is_not_confirmed_after_a_change() {
    type Change = fn(&Repo) -> Box<dyn FnOnce()>;
    let changes: [(&str, Change); 5] = [
        ("an edit elsewhere", |r| {
            let path = r.path("used.mjs");
            Box::new(move || fs::write(path, "export default 3;").unwrap())
        }),
        ("the test itself", |r| {
            let path = r.path("x.test.mjs");
            Box::new(move || fs::write(path, format!("{FAIL}// again")).unwrap())
        }),
        ("settings", |r| {
            let path = r.path("squeal.config.json");
            let text = fs::read_to_string(&path).unwrap();
            let text = text.replace("*.test.mjs", "[a-x]*.test.mjs");
            Box::new(move || fs::write(path, text).unwrap())
        }),
        ("a new test", |r| {
            let path = r.path("new.test.mjs");
            Box::new(move || fs::write(path, PASS).unwrap())
        }),
        ("a test less", |r| {
            let path = r.path("wide007.test.mjs");
            Box::new(move || fs::remove_file(path).unwrap())
        }),
    ];
    for (what, change) in changes {
        for before in [true, false] {
            let r = ran(PASS, FAIL);
            let change = change(&r);
            if before {
                change();
            } else {
                BEFORE_QUESTION.set(Some(change));
            }
            // A hook that new settings overtake ends, as without a question.
            if what == "settings" && !before {
                assert!(r.try_hook().is_err());
            }
            let text = r.says();
            assert!(BEFORE_QUESTION.take().is_none(), "{what}: not asked");
            assert!(text.contains("PASS -> FAIL"), "{what}, {before}: {text}");
            assert!(!confirmed(&text), "{what}, {before}: {text}");
        }
    }
}

/// The runner that lists the rest is lost, so nothing else is to come of it.
#[test]
#[ignore = "requires paired Node executables"]
fn news_of_a_first_part_is_not_confirmed_after_its_lane_is_lost() {
    let r = ran(PASS, FAIL);
    r.signal("-KILL");
    wait_for(|| !r.engine().last().unwrap().first);
    let text = r.says();
    assert!(text.contains("PASS -> FAIL") && !confirmed(&text), "{text}");
}

/// Two files with news, and the store holds another key for one of them.
#[test]
#[ignore = "requires paired Node executables"]
fn one_file_that_is_not_current_leaves_the_whole_message_unconfirmed() {
    for planted in [false, true] {
        let mut r = Repo::new();
        r.run("y", PASS);
        r.told("y.test.mjs", "FAIL -> PASS");
        r.restarted_with(FAIL, Some(&format!("// again\n{FAIL}")));
        r.end_run();
        wait_for(|| r.ended("x", FAIL) && r.ended("y", FAIL));
        if planted {
            r.plant("y.test.mjs");
        }
        let text = r.says();
        assert_eq!(text.matches("PASS -> FAIL").count(), 2, "{text}");
        assert_eq!(confirmed(&text), !planted, "{text}");
    }
}

/// The engine has said yes, and then the row that it spoke of is another one.
#[test]
#[ignore = "requires paired Node executables"]
fn a_result_replaced_after_the_answer_is_not_told_as_confirmed() {
    let r = Arc::new(ran(PASS, FAIL));
    let other = r.clone();
    let run = move || std::thread::scope(|s| drop(s.spawn(|| other.plant("x.test.mjs")).join()));
    AFTER_LOOK.set(Some(Box::new(run)));
    let text = r.says();
    assert!(AFTER_LOOK.take().is_none(), "no answer to compare");
    assert!(text.contains("PASS -> FAIL") && !confirmed(&text), "{text}");
}

/// One engine thread answers one question at a time. The hook that comes second
/// tells no less than before, and neither says more than it knows.
#[test]
#[ignore = "requires paired Node executables"]
fn two_hooks_at_once_tell_the_same_news() {
    let mut r = Repo::new();
    let mut hook = event(
        Harness::ClaudeCode,
        "main",
        None,
        Event::Prompt { interactive: true },
    );
    hook.session = "second".into();
    let told = spoken(&r.f, &r.id, &hook, &[header::OPENING]);
    vote(&r.f, &r.id, &hook, told, true);
    r.restarted(FAIL);
    r.end_run();
    wait_for(|| r.ended("x", FAIL));
    let both = Arc::new(Barrier::new(2));
    let texts = std::thread::scope(|s| {
        ["s", "second"]
            .map(|session| {
                let (r, both) = (&r, both.clone());
                s.spawn(move || {
                    BEFORE_QUESTION.set(Some(Box::new(move || _ = both.wait())));
                    r.says_in(session)
                })
            })
            .map(|hook| hook.join().unwrap())
    });
    assert!(
        texts.iter().all(|t| t.contains("PASS -> FAIL")),
        "{texts:?}"
    );
    assert!(texts.iter().any(|t| confirmed(t)), "{texts:?}");
}

/// The hook has most of its time for the answer: no other comparison follows.
#[test]
#[ignore = "requires paired Node executables"]
fn an_answer_that_takes_longer_still_confirms_the_news() {
    let r = ran(PASS, FAIL);
    r.git(".slower", true);
    let (text, asked) = r.asks();
    assert!(asked && confirmed(&text), "{text}");
}

/// The hook ends in its time all the same, and tells what is recorded. For a
/// while the next ones of this agent do not wait for that answer.
#[test]
#[ignore = "requires paired Node executables"]
fn a_question_without_an_answer_costs_one_hook() {
    for (before, after) in [(PASS, FAIL), (FAIL, PASS)] {
        let r = ran(before, after);
        r.git(".stuck", true);
        for question in [true, false] {
            let (text, asked) = r.asks();
            assert!(text.contains(" -> ") && !confirmed(&text), "{text}");
            assert_eq!(asked, question);
        }
        r.git(".stuck", false);
    }
}
