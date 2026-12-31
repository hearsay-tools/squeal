//! 032-1066: a Stop compares its evidence with the disk once, not three times.
//! What the disk or a run changes between its reads is found all the same.
use super::*;
use crate::hook_read::BEFORE_SIDES;
use std::cell::Cell;

/// The Stop has three reads: the first look, that of the news, and that of the
/// end. Each runs this before it is compared.
fn before_read(n: usize, seen: Rc<Cell<usize>>, f: Box<dyn FnOnce()>) {
    BEFORE_SIDES.set(Some(Box::new(move || {
        seen.set(seen.get() + 1);
        if seen.get() == n {
            f();
            count(seen);
        } else {
            before_read(n, seen, f);
        }
    })));
}
fn count(seen: Rc<Cell<usize>>) {
    BEFORE_SIDES.set(Some(Box::new(move || {
        seen.set(seen.get() + 1);
        count(seen);
    })));
}

/// `x` has passed for its group, and the session has nothing more to hear.
fn told() -> Rc<Bed> {
    let b = red(Harness::ClaudeCode);
    b.told_live();
    let test = format!("{DEP}test('red',()=>{{}});");
    fs::write(b.c.f.settings.root.join("x.test.mjs"), test).unwrap();
    let h = b.c.handle();
    wait(|| {
        let _ = h.request_groups(&["suite"], end());
        h.evidence(end())
            .is_ok_and(|e| !e.files.is_empty() && e.files.iter().all(|f| f.current))
    });
    // It tells the pass first.
    wait(|| match b.stop() {
        Ok(Reply::Answer {
            report: Some(id), ..
        }) => {
            b.c.vote("main", id, true);
            false
        }
        reply => reply.as_ref().is_ok_and(ends),
    });
    Rc::new(b)
}

/// The turn ends without a word.
fn ends(reply: &Reply) -> bool {
    let silent = Answer::Silent;
    matches!(reply, Reply::Answer { report: None, answer, .. } if *answer == silent)
}

impl Bed {
    fn edit(&self) {
        fs::write(
            self.c.f.settings.root.join("lib/dep.mjs"),
            "export default 2;",
        )
        .unwrap();
    }
    fn revision(&self) -> i64 {
        self.c.handle().evidence(end()).unwrap().revision
    }
}

/// Before the comparison of the news: this Stop does not end the turn as if the
/// required group had run on the files of now. On a fast host the group has run
/// on them before the Stop ends, and then the end is of that revision.
#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_before_the_one_comparison_is_found() {
    for read in [1, 2] {
        let b = told();
        let old = b.revision();
        let seen = Rc::new(Cell::new(0));
        let editor = b.clone();
        before_read(read, seen.clone(), Box::new(move || editor.edit()));
        let reply = b.stop();
        BEFORE_SIDES.take();
        assert!(seen.get() >= read, "{}", seen.get());
        if reply.as_ref().is_ok_and(ends) {
            let idle = b.c.turn("main").unwrap().0.idle.unwrap();
            assert!(
                idle.revision > Some(old),
                "read {read}: {:?}",
                idle.revision
            );
        }
    }
}

/// After it: the same as an edit just after the Stop. The end is of the
/// revision that was compared, so a later reader sees that it is not of now.
#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_after_the_comparison_leaves_the_end_at_its_revision() {
    let b = told();
    let old = b.revision();
    let seen = Rc::new(Cell::new(0));
    let editor = b.clone();
    before_read(3, seen.clone(), Box::new(move || editor.edit()));
    let reply = b.stop();
    BEFORE_SIDES.take();
    assert!(seen.get() >= 3);
    let new = b.revision();
    assert!(new > old);
    if reply.as_ref().is_ok_and(ends) {
        let idle = b.c.turn("main").unwrap().0.idle.unwrap();
        assert_eq!(idle.revision, Some(old));
    }
    assert!(!b.stop().as_ref().is_ok_and(ends));
}

/// The store lost the key between them, with nothing on the disk.
#[test]
#[ignore = "requires paired Node executables"]
fn a_store_that_moved_after_the_comparison_ends_no_turn() {
    let b = told();
    let seen = Rc::new(Cell::new(0));
    let writer = b.clone();
    before_read(
        3,
        seen.clone(),
        Box::new(move || writer.store("UPDATE main.test_file_keys SET key=NULL")),
    );
    let reply = b.stop();
    BEFORE_SIDES.take();
    assert!(seen.get() >= 3, "{}", seen.get());
    assert!(!reply.as_ref().is_ok_and(ends));
}

/// A Stop that tells a failure compares it with the disk right before.
#[test]
#[ignore = "requires paired Node executables"]
fn an_edit_before_a_failure_is_told_is_found() {
    for read in [1, 2] {
        let b = Rc::new(red(Harness::ClaudeCode));
        let seen = Rc::new(Cell::new(0));
        let editor = b.clone();
        before_read(read, seen.clone(), Box::new(move || editor.edit()));
        let reply = b.stop();
        BEFORE_SIDES.take();
        assert!(seen.get() >= read, "{}", seen.get());
        let text = reply.map(|r| format!("{:?}", r.encode()));
        // It waits for the group, or holds the turn for it. A failure that it
        // tells is of before the edit, or of a run after it.
        let old = |t: &String| {
            !t.contains("FAIL")
                || t.contains("revision 1 pending") && t.contains("0 of 1 test")
                || t.contains("run at revision 1")
        };
        assert!(
            text.as_ref().is_err() || text.as_ref().is_ok_and(old),
            "{text:?}"
        );
    }
}
