//! 032-878: a Stop's evidence also moves when an analysis records a result
//! between its two reads of the code and lint facts, and when the engine starts
//! to look at an edit after it answered. Such a Stop reads again, as it does for
//! a run that starts (032-556). Before, it ended without its answer.
use super::policy::{block, delayed};
use super::*;
use crate::hook_read::{BEFORE_FRESH, BEFORE_SIDES, LOOKING};
use crate::registration::BEFORE_CONFIRM;
use std::{cell::Cell, rc::Rc};

const CODE: &str = r#""checks":[{"name":"suite","runner":"nodeTest","at":"stop"}],
    "complexity":{"enabled":true,"blocking":true}"#;

/// A function that is over the limit since before every session.
const OVER: &str = r#"
 INSERT INTO checks VALUES(1001,'x.ts','fn',0);
 INSERT INTO files VALUES('@id','x.ts','a','typescript',1,128,1,0);
 INSERT INTO counts VALUES('a','typescript',1,'[{"qualifiedName":"fn","occurrence":0,"range":{"startLine":2},"complexity":23}]','[]',1);
 INSERT INTO states VALUES('@id',1001,'complexity','fail',23,20,10,'a',1,NULL,NULL);
 INSERT INTO transitions VALUES(NULL,'@id',1001,'complexity','pass-to-fail','pass','fail',18,23,20,0,100);"#;
/// It went over during this session.
const EDITED: &str = "UPDATE states SET edited_revision=2,edited_at=110 WHERE check_id=1001;
 INSERT INTO transitions VALUES(NULL,'@id',1001,'complexity','pass-to-fail','pass','fail',18,23,20,2,110);";

/// Each read compares the facts once more before it answers.
fn at_the_first(f: impl FnOnce() + 'static) -> Rc<Cell<usize>> {
    let seen = Rc::new(Cell::new(0));
    count(seen.clone(), Some(Box::new(f)));
    seen
}
fn count(seen: Rc<Cell<usize>>, f: Option<Box<dyn FnOnce()>>) {
    BEFORE_SIDES.set(Some(Box::new(move || {
        seen.set(seen.get() + 1);
        if let Some(f) = f {
            f();
        }
        count(seen, None);
    })));
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_analysis_during_a_first_stop_costs_a_second_read_not_the_answer() {
    let c = Rc::new(Case::new(Harness::Codex, CODE, RED));
    c.wait_code();
    let writes = c.clone();
    let seen = at_the_first(move || writes.sql(StoreKind::Code, OVER));
    let (text, id) = block(c.request(delayed(false)));
    BEFORE_SIDES.take();
    assert!(text.contains("sq run suite --wait"), "{text}");
    assert!(id.is_none());
    assert_eq!(seen.get(), 2);
    // One registration and one counted hold.
    assert_eq!(c.turn("main").unwrap().0.holds, 1);
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_analysis_during_a_registered_stop_is_in_its_answer() {
    let c = Rc::new(Case::new(Harness::Codex, CODE, RED));
    c.wait_code();
    c.sql(StoreKind::Code, OVER);
    c.open("main");
    let writes = c.clone();
    let seen = at_the_first(move || writes.sql(StoreKind::Code, EDITED));
    let (text, _) = block(c.request(delayed(false)));
    BEFORE_SIDES.take();
    assert!(text.contains("sq code --changed"), "{text}");
    assert!(seen.get() >= 2, "{}", seen.get());
}

/// An edit after the engine's answer: only the sample of the engine shows it.
fn stops_while_the_engine_looks(registered: bool) {
    let c = Case::new(Harness::Codex, REQUIRED, RED);
    let looks = || LOOKING.set(true);
    if registered {
        c.open("main");
        BEFORE_FRESH.set(Some(Box::new(looks)));
    } else {
        BEFORE_CONFIRM.set(Some(Box::new(looks)));
    }
    let (text, _) = block(c.request(delayed(false)));
    assert!(BEFORE_FRESH.take().is_none() && BEFORE_CONFIRM.take().is_none());
    assert!(!LOOKING.take(), "no read met it");
    assert!(text.contains("sq run suite --wait"), "{text}");
    assert_eq!(c.turn("main").unwrap().0.holds, 1);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_first_stop_answers_while_the_engine_looks_at_an_edit() {
    stops_while_the_engine_looks(false);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_registered_stop_answers_while_the_engine_looks_at_an_edit() {
    stops_while_the_engine_looks(true);
}

/// After an edit the engine publishes several times within half a second. Such a
/// Stop used up its five reads with more than a second left (032-917).
#[test]
#[ignore = "requires paired Node executables"]
fn a_stop_that_needs_a_sixth_read_answers() {
    fn looks(n: usize, seen: Rc<Cell<usize>>) {
        BEFORE_FRESH.set(Some(Box::new(move || {
            seen.set(n);
            LOOKING.set(n < 6);
            looks(n + 1, seen);
        })));
    }
    let c = Case::new(Harness::Codex, REQUIRED, RED);
    c.open("main");
    let seen = Rc::new(Cell::new(0));
    looks(1, seen.clone());
    let reply = call(&c.f, &c.id, {
        let mut hook = delayed(false);
        hook.harness = c.who;
        hook
    });
    assert!(BEFORE_FRESH.take().is_some() && !LOOKING.take());
    let reply = reply.unwrap_or_else(|e| panic!("{e:?} at read {}", seen.get()));
    let (text, _) = block(reply);
    assert!(text.contains("sq run suite --wait"), "{text}");
    assert!(seen.get() >= 6, "{}", seen.get());
    assert_eq!(c.turn("main").unwrap().0.holds, 1);
}
