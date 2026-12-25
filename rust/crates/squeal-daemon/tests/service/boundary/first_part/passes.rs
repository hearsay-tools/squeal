//! 032-584: a saved pass of a first part, while the rest is still listed. The
//! hook tells it for its own file, after a look at the disk.
use super::*;

/// The daemon started with this content of `x`, and has run it.
pub(super) fn ran(before: &str, after: &str) -> Repo {
    let mut r = Repo::new();
    if before == FAIL {
        r.run("x", FAIL);
        r.told("x.test.mjs", "PASS -> FAIL");
    }
    r.restarted(after);
    r.end_run();
    wait_for(|| r.ended("x", after));
    assert!(r.listing());
    r
}

impl Repo {
    /// As after a question that the engine did not answer in time.
    fn asks_no_question(&self) {
        self.engine().pause("s\nmain\nnamed".into());
    }
    pub(super) fn engine(&self) -> crate::registration::Handle {
        let mut registry = self.f.service.registry.lock().unwrap();
        let entry = registry.engine(&self.f.settings.root, end()).unwrap();
        entry.unwrap().handle.clone()
    }
    pub(super) fn listing(&self) -> bool {
        self.keys() == 1 && self.status()["observation"]["ready"].as_bool() == Some(false)
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_fix_is_told_before_the_rest_is_listed() {
    let r = ran(FAIL, PASS);
    // Not one lucky hook. A message that the host drops is offered again.
    for _ in 0..3 {
        let Reply::Answer {
            report: Some(report),
            answer: Answer::Context(text),
            ..
        } = r.try_hook().unwrap()
        else {
            panic!("the fix is withheld")
        };
        assert!(text.as_str().unwrap().contains("FAIL -> PASS"), "{text:?}");
        vote(&r.f, &r.id, &tool(), report, false);
    }
    r.told("x.test.mjs", "FAIL -> PASS");
    r.silent();
    assert!(r.listing());
    r.list();
    r.silent();
    r.run("x", FAIL);
    r.told("x.test.mjs", "PASS -> FAIL");
    r.silent();
}

/// The pass was true, and is still in the store. The engine has not seen the
/// edit either: only the disk has it. It comes before the engine compares, or
/// before the hook does without a word of the engine (032-715).
#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_after_the_read_withholds_the_fix() {
    use crate::hook_read::{BEFORE_LOOK, BEFORE_QUESTION};
    for (asks, seam) in [(true, &BEFORE_QUESTION), (false, &BEFORE_LOOK)] {
        let r = ran(FAIL, PASS);
        if !asks {
            r.asks_no_question();
        }
        let file = r.f.settings.root.join("x.test.mjs");
        let broken = format!("{FAIL}// again");
        let edit = broken.clone();
        seam.set(Some(Box::new(move || fs::write(file, edit).unwrap())));
        let reply = r.try_hook();
        let looked = seam.take().is_none();
        assert!(looked, "the pass was not compared with the disk");
        let silent = |r: &Reply| matches!(r, Reply::Answer { report: None, .. });
        assert!(reply.as_ref().is_ok_and(silent), "{:?}", reply.err());
        r.list();
        wait_for(|| r.ended("x", &broken));
        // The pass was never told, but the same failure is a new one (032-576).
        r.told("x.test.mjs", "PASS -> FAIL");
        r.silent();
        r.run("x", PASS);
        r.told("x.test.mjs", "FAIL -> PASS");
        r.silent();
    }
}

/// Without a pass to tell nothing is compared, as before.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_alone_costs_no_look_at_the_disk() {
    let r = ran(PASS, FAIL);
    crate::hook_read::BEFORE_LOOK.set(Some(Box::new(|| ())));
    r.told("x.test.mjs", "PASS -> FAIL");
    assert!(crate::hook_read::BEFORE_LOOK.take().is_some());
    r.silent();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_fix_and_a_failure_are_one_message() {
    let mut r = Repo::new();
    r.run("y", PASS);
    r.told("y.test.mjs", "FAIL -> PASS");
    r.run("x", FAIL);
    r.told("x.test.mjs", "PASS -> FAIL");
    r.restarted_with(PASS, Some(&format!("// again\n{FAIL}")));
    r.end_run();
    wait_for(|| r.ended("x", PASS) && r.ended("y", FAIL));
    let Reply::Answer {
        report: Some(report),
        answer: Answer::Context(text),
        ..
    } = r.hook()
    else {
        panic!("two files have news")
    };
    let text = text.as_str().unwrap();
    assert_eq!(text.matches("FAIL -> PASS").count(), 1, "{text}");
    assert_eq!(text.matches("PASS -> FAIL").count(), 1, "{text}");
    vote(&r.f, &r.id, &tool(), report, true);
    r.silent();
    r.list();
    r.silent();
}
