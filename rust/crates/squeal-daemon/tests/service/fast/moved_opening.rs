//! 032-894: a run starts or a result is stored after a first Stop's last
//! comparison with the disk and before its registration is written. The job
//! that writes it sees this, writes nothing, and the Stop reads again.
use super::moved::failures;
use super::policy::{block, delayed};
use super::*;
use crate::hook_read::{BEFORE_FRESH, BEFORE_OPENING};
use std::{cell::Cell, rc::Rc};

/// Calls `f` before each opening, with its number.
fn openings(f: impl Fn(usize) + 'static) -> Rc<Cell<usize>> {
    fn next(n: usize, seen: Rc<Cell<usize>>, f: Rc<dyn Fn(usize)>) {
        BEFORE_OPENING.set(Some(Box::new(move || {
            seen.set(n);
            f(n);
            next(n + 1, seen, f);
        })));
    }
    let seen = Rc::new(Cell::new(0));
    next(1, seen.clone(), Rc::new(f));
    seen
}

/// A run stores its start beside the engine's own step, and is over by the next
/// read.
fn short_run(c: &Rc<Case>) {
    c.sql(
        StoreKind::Main,
        "UPDATE main.test_file_keys SET pending='running'",
    );
    let c = c.clone();
    BEFORE_FRESH.set(Some(Box::new(move || {
        c.sql(
            StoreKind::Main,
            "UPDATE main.test_file_keys SET pending=NULL",
        );
    })));
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_run_that_starts_just_before_the_registration_costs_a_second_read_not_the_answer() {
    let c = Rc::new(Case::new(Harness::Codex, REQUIRED, RED));
    let (run, before) = (c.clone(), failures(&c));
    let seen = openings(move |n| {
        if n == 1 {
            short_run(&run);
        }
    });
    let (text, id) = block(c.main(false));
    BEFORE_OPENING.take();
    assert!(
        id.is_none() && text.contains("sq run suite --wait"),
        "{text}"
    );
    assert!(BEFORE_FRESH.take().is_none());
    assert_eq!(seen.get(), 2);
    // One registration and one counted hold, and no job of the writer failed.
    assert_eq!(c.turn("main").unwrap().0.holds, 1);
    assert_eq!(failures(&c), before);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_first_stop_whose_every_opening_moves_ends_in_time_and_opens_nothing() {
    let c = Rc::new(Case::new(Harness::Codex, REQUIRED, RED));
    let (moves, before) = (c.clone(), failures(&c));
    let seen = openings(move |n| {
        moves.sql(
            StoreKind::Main,
            &format!("INSERT OR REPLACE INTO meta(key,value) VALUES('head-move.@id','{n}')"),
        );
    });
    let mut hook = delayed(false);
    hook.harness = c.who;
    let began = Instant::now();
    let reply = c.f.service.dispatch(
        Request::Hook {
            registration: c.id.clone(),
            root: c.f.settings.root.clone(),
            hook,
        },
        began + Duration::from_millis(1800),
    );
    BEFORE_OPENING.take();
    assert!(reply.is_err());
    assert!(began.elapsed() < Duration::from_millis(1850));
    assert!((2..=7).contains(&seen.get()), "{}", seen.get());
    assert!(c.turn("main").is_none());
    assert_eq!(failures(&c), before);
    c.sql(
        StoreKind::Main,
        "DELETE FROM meta WHERE key='head-move.@id'",
    );
    // The next Stop is still the first one.
    let (_, id) = block(c.request(delayed(false)));
    assert!(id.is_none());
    assert_eq!(c.turn("main").unwrap().0.holds, 1);
}

/// A later opening starts at least 300 ms before the end of the Stop's 1450. It
/// may use them, and does not end as a failed job of the writer (032-1055).
#[test]
#[ignore = "requires paired Node executables"]
fn a_second_opening_may_use_the_last_300_ms() {
    let c = Rc::new(Case::new(Harness::Codex, REQUIRED, RED));
    let (run, before) = (c.clone(), failures(&c));
    let began = Instant::now();
    let seen = openings(move |n| match n {
        1 => short_run(&run),
        _ => std::thread::sleep(Duration::from_millis(1200).saturating_sub(began.elapsed())),
    });
    let (text, id) = block(c.request(delayed(false)));
    let took = began.elapsed();
    BEFORE_OPENING.take();
    assert!(
        id.is_none() && text.contains("sq run suite --wait"),
        "{text}"
    );
    assert!(took < Duration::from_millis(1500), "{took:?}");
    assert_eq!(seen.get(), 2);
    assert_eq!(c.turn("main").unwrap().0.holds, 1);
    assert_eq!(failures(&c), before);
}
