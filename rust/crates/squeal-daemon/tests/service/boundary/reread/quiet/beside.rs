//! A result that lands beside a Stop, and a Stop that ends before it.
use super::*;
use crate::hook_read::{BEFORE_END, BEFORE_SIDES};
use std::{cell::Cell, rc::Rc};

/// Runs `then` before look `n` of the next hook of this thread at the disk.
fn before_look(n: usize, then: impl FnOnce() + 'static) {
    BEFORE_FRESH.set(Some(Box::new(move || match n {
        1 => then(),
        _ => before_look(n - 1, then),
    })));
}

/// What the hook that waits tells of a failure, as a count of its changes. With
/// `late` it is polled until it does.
fn woken(p: &Pair, late: bool) -> usize {
    let waits = Event::Wait { timeout_ms: 60_000 };
    let waits = event(Harness::ClaudeCode, "main", None, waits);
    let by = end();
    let mut reply = call(&p.f, &p.id, waits.clone()).unwrap();
    // It tells nothing before the second run of the failure has ended.
    while late && let Reply::Pending { wait, retry_ms } = reply {
        assert!(Instant::now() < by, "the wait never told it");
        thread::sleep(Duration::from_millis(retry_ms.into()));
        let poll = Hook {
            action: Action::Poll(wait),
            ..waits.clone()
        };
        reply = call(&p.f, &p.id, poll).unwrap();
    }
    match reply {
        Reply::Answer {
            report: Some(report),
            answer: Answer::Wake(text),
            ..
        } => {
            vote(&p.f, &p.id, &waits, report, true);
            changes(text.as_str())
        }
        Reply::Pending { .. } => 0,
        _ => panic!("expected a wake or a wait"),
    }
}

fn changes(text: Option<&str>) -> usize {
    text.map_or(0, |text| text.matches("PASS -> FAIL").count())
}

/// The result of the edited file lands after the decode: before the Stop (0),
/// or before one of its two looks, for news and to end the turn. The Stop reads
/// that one file again. The hook that waits tells what came after the news.
/// On a slow macOS a late notice of the edit can refuse a read of the Stop. It
/// then reads once more, or ends beside the run without its next look (the
/// tests below). Such a try must tell it once too, but it proves no look.
#[test]
#[ignore = "requires paired Node executables"]
fn a_result_that_lands_before_or_in_a_stop_is_told_once() {
    for look in 0..=2 {
        let mut seen = vec![];
        let proved = (0..10).any(|_| {
            seen.push(told_once(look));
            // Each of the two results can come between two reads of a slow Stop.
            let most = if look == 0 { 1 } else { 2 };
            seen.last()
                .unwrap()
                .is_some_and(|n| (1..=most).contains(&n))
        });
        assert!(proved, "look {look}, reads of each Stop: {seen:?}");
    }
}

/// How often the Stop read the file, or None if it ended before `look`.
fn told_once(look: usize) -> Option<usize> {
    let p = Pair::decoding(|| ());
    FETCHED.take();
    let lands = Rc::new(Cell::new(Some(p.lands())));
    let land = {
        let lands = lands.clone();
        move || lands.take().unwrap()()
    };
    if look == 0 {
        land();
        // A new failure runs once more, and that result is read as well.
        landed(&p.f, &p.id, "x.test.mjs", FAIL);
    } else {
        before_look(look, land);
    }
    let told = p.ends().unwrap();
    let mut read = Some(FETCHED.take());
    BEFORE_FRESH.take();
    if let Some(lands) = lands.take() {
        lands();
        read = None;
    }
    let by_stop = read.is_some() && look < 2;
    let by = (changes(told.as_deref()), woken(&p, !by_stop));
    let once = if by_stop { (1, 0) } else { (0, 1) };
    assert_eq!(by, once, "look {look}, read {read:?}");
    p.silent();
    read
}

impl Pair {
    /// The next Stop is refused at its first read, before it looks at the disk:
    /// another worktree saves a result meanwhile. A late notice of an edit that
    /// the engine has taken in already does the same.
    fn refused(&self) {
        let writer = self.f.service.writers[0].clone();
        BEFORE_SIDES.set(Some(Box::new(move || {
            let job = writer::Job::new("engine", writer::Priority::Edit, |tx| {
                tx.execute_batch(
                    "INSERT INTO meta VALUES('dev.inventory.growth','1')
                     ON CONFLICT(key) DO UPDATE SET value=CAST(value AS INTEGER)+1",
                )
            });
            let saved = writer.submit(job).unwrap().wait_until(end());
            assert!(matches!(saved, writer::Completion::Committed(())));
        })));
    }
}

/// It ends the turn beside the run and says nothing. A result that lands after
/// that is told by the hook that waits, as after any other Stop.
#[test]
#[ignore = "requires paired Node executables"]
fn a_stop_that_is_refused_before_its_first_look_leaves_a_later_result_to_the_wait() {
    let p = Pair::decoding(|| ());
    p.refused();
    before_look(1, || panic!("a look"));
    assert_eq!(p.ends(), Ok(None));
    assert!(BEFORE_FRESH.take().is_some());
    p.lands()();
    assert_eq!(woken(&p, true), 1);
    p.silent();
}

/// That Stop reads the store once more to write its end.
#[test]
#[ignore = "requires paired Node executables"]
fn a_stop_that_is_refused_before_its_first_look_tells_a_result_before_its_end() {
    let p = Pair::decoding(|| ());
    p.refused();
    BEFORE_END.set(Some(Box::new(p.lands())));
    let told = p.ends().unwrap();
    assert!(BEFORE_END.take().is_none());
    assert_eq!((changes(told.as_deref()), woken(&p, false)), (1, 0));
    p.silent();
}
