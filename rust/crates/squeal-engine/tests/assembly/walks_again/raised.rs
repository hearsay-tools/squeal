//! 032-1377: a test that somebody waits for starts before the others of the
//! same edit, from the first run after the list on.
use super::*;

const READERS: [usize; 6] = [7, 8, 9, 10, 11, 12];
/// No edit's own test, and the last one in the queue.
const LAST: usize = 12;

/// Six tests read one source. Nothing here is a long listing.
fn six(name: &str) -> (Scratch, WorktreeEngine, Log) {
    listed_over(name, 99, |t| {
        t.write("shared.mjs", "export default 1;");
        for n in READERS {
            let text = "import test from 'node:test';import './shared.mjs';test('x',()=>{});";
            t.write(&test(n), text);
        }
        // It needs the most time, so its place is behind the others.
        let wait = "await new Promise(r=>setTimeout(r,400))";
        let text = format!(
            "import test from 'node:test';import './shared.mjs';test('x',async()=>{{{wait}}});"
        );
        t.write(&test(LAST), &text);
    })
}

/// The tests whose runs are the next to start, when none goes on.
fn starts(e: &mut WorktreeEngine, log: &mut Log) -> Vec<String> {
    let running = |e: &WorktreeEngine| -> Vec<_> {
        let files = e.status().files.into_iter();
        let files = files.filter(|f| matches!(f.phase, Some(Phase::Running(_))));
        files.map(|f| f.file.path).collect()
    };
    log.until(e, |_, e| !running(e).is_empty());
    running(e)
}

/// Every test of the edit has run once, and no other.
fn ran_once(log: &Log) {
    let mut ran = log.runs.concat();
    ran.sort();
    assert_eq!(ran, READERS.map(test), "{:?}", log.runs);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_test_that_somebody_waits_for_starts_first() {
    for (name, waits) in [("raised", true), ("nobody", false)] {
        let (t, mut e, mut log) = six(name);
        e.set_asked(true);
        if waits {
            // Also one that the edit does not reach, and one that is no test.
            e.raise(&[test(LAST), test(3), "shared.mjs".into(), "none".into()]);
        }
        edit(&t, &mut e, "shared.mjs");
        let first = starts(&mut e, &mut log);
        assert_eq!(first.contains(&test(LAST)), waits, "{first:?}");
        log.rest(&mut e);
        ran_once(&log);
        assert_as_fresh(&t, e);
    }
}

/// The question comes when they are queued already.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_queued_test_that_somebody_waits_for_starts_next() {
    let (t, mut e, mut log) = six("queued");
    edit(&t, &mut e, "shared.mjs");
    let before = starts(&mut e, &mut log);
    assert!(!before.contains(&test(LAST)), "{before:?}");
    e.raise(&[test(LAST)]);
    let mut next = before.clone();
    while next.iter().any(|f| before.contains(f)) {
        log.step(&mut e);
        next = starts(&mut e, &mut log);
    }
    assert!(next.contains(&test(LAST)), "{before:?} {next:?}");
    log.rest(&mut e);
    ran_once(&log);
    assert_as_fresh(&t, e);
}

/// Nobody waits any more, so the next edit has its own order.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_wait_that_ended_raises_nothing() {
    let (t, mut e, mut log) = six("ended");
    e.set_asked(true);
    e.raise(&[test(LAST)]);
    e.set_asked(false);
    edit(&t, &mut e, "shared.mjs");
    let first = starts(&mut e, &mut log);
    assert!(!first.contains(&test(LAST)), "{first:?}");
    log.rest(&mut e);
    ran_once(&log);
    assert_as_fresh(&t, e);
}

/// An edit follows each run, and somebody always waits for a test of it. What
/// else is queued still has its turn.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn waits_and_edits_that_go_on_leave_the_others_a_turn() {
    let (t, mut e, mut log) = six("turns");
    e.set_asked(true);
    e.raise(&[test(LAST)]);
    edit(&t, &mut e, "shared.mjs");
    let others = || READERS.into_iter().filter(|&n| n != LAST).map(test);
    for round in 1..=12 {
        log.until(&mut e, |log, _| log.runs.len() >= round);
        if others().all(|f| log.ran().contains(f.as_str())) {
            break;
        }
        edit(&t, &mut e, &test(LAST));
    }
    let left: Vec<_> = others()
        .filter(|f| !log.ran().contains(f.as_str()))
        .collect();
    assert!(left.is_empty(), "{left:?} of {:?}", log.runs);
    log.rest(&mut e);
    assert_as_fresh(&t, e);
}
