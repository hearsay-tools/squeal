//! 032-556: a run starts or ends while a Stop reads. With the shared test pool a
//! run starts some ms after the result before it, so a Stop meets this in
//! normal use. The seam is the moment before the Stop's last comparison.
use super::policy::{block, delayed};
use super::*;
use crate::registration::{BEFORE_CONFIRM, Handle};
use std::cell::Cell;
use std::rc::Rc;

/// Runs until the test makes `go` in its temporary directory.
const GATE: &str = r#"import test from 'node:test';
import {existsSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {setTimeout} from 'node:timers/promises';
test('gate',async()=>{
 const dir=tmpdir();
 const end=Date.now()+15000;
 while(!existsSync(dir+'/go')){if(Date.now()>end)throw Error('test gate');await setTimeout(10)}
});"#;

/// Starts the run and returns once a Stop can see it, not once its Node is up:
/// that took a busy machine a second, and it is the Stop's time.
fn running(h: &Handle) {
    assert_eq!(h.request_groups(&["suite"], end()).unwrap(), 1);
    wait(|| h.last().is_ok_and(|o| o.running && !o.pending));
}

/// Calls `f` before each last comparison, with its number.
fn before_each(n: usize, seen: Rc<Cell<usize>>, f: Rc<dyn Fn(usize)>) {
    BEFORE_CONFIRM.set(Some(Box::new(move || {
        seen.set(n);
        f(n);
        before_each(n + 1, seen, f);
    })));
}

fn comparisons(f: impl Fn(usize) + 'static) -> Rc<Cell<usize>> {
    let seen = Rc::new(Cell::new(0));
    before_each(1, seen.clone(), Rc::new(f));
    seen
}

pub(super) fn failures(c: &Case) -> [u64; 3] {
    [0, 1, 2].map(|i| c.f.service.writers[i].stats().failures)
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_run_that_starts_during_a_first_stop_costs_a_second_read_not_the_answer() {
    let c = Case::new(Harness::Codex, REQUIRED, GATE);
    let (h, before) = (c.handle(), failures(&c));
    let seen = comparisons(move |n| {
        if n == 1 {
            running(&h);
        }
    });
    let (text, id) = block(c.main(false));
    BEFORE_CONFIRM.take();
    assert!(id.is_none(), "{text}");
    // The answer is from the second read: the file runs now.
    assert!(text.contains("1 pending."), "{text}");
    assert_eq!(seen.get(), 2);
    // One registration and one counted hold, nothing written for the first.
    assert_eq!(c.turn("main").unwrap().0.holds, 1);
    assert_eq!(failures(&c), before);
    fs::write(c.handle().temp().join("go"), "").unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_run_that_starts_during_a_registered_stop_does_not_cost_the_answer() {
    let c = Case::new(Harness::Codex, REQUIRED, GATE);
    c.open("main");
    let h = c.handle();
    let seen = comparisons(move |n| {
        if n == 1 {
            running(&h);
        }
    });
    let (text, id) = block(c.request(delayed(false)));
    BEFORE_CONFIRM.take();
    assert!(text.contains("sq run suite --wait"), "{text}");
    // What moved the first comparison was read again, and the hold counts once.
    assert!((2..=4).contains(&seen.get()), "{}", seen.get());
    if let Some(id) = id {
        c.vote("main", id, true);
    }
    assert_eq!(c.turn("main").unwrap().0.holds, 1);
    fs::write(c.handle().temp().join("go"), "").unwrap();
}

/// The first read takes long and then finds that the engine moved, as beside one
/// that just started. The answer and the number of reads. A `delayed` Stop has
/// 1450 ms, and 300 of them are for the vote: after `LONG` another read as long
/// does not fit, but one that takes 400 ms does.
fn after_a_long_read(c: &Case) -> (Result<Reply, Refusal>, usize) {
    const LONG: Duration = Duration::from_millis(600);
    const LIMIT: Duration = Duration::from_millis(1450);
    let h = c.handle();
    let began = Instant::now();
    let seen = comparisons(move |n| {
        if n == 1 {
            running(&h);
            // A slow machine has used a part of it by now.
            std::thread::sleep(LONG.saturating_sub(began.elapsed()));
        }
    });
    let mut hook = delayed(false);
    hook.harness = c.who;
    let request = Request::Hook {
        registration: c.id.clone(),
        root: c.f.settings.root.clone(),
        hook,
    };
    let reply = c.f.service.dispatch(request, end());
    let took = began.elapsed();
    BEFORE_CONFIRM.take();
    fs::write(c.handle().temp().join("go"), "").unwrap();
    assert!(took < LIMIT + Duration::from_millis(50), "{took:?}");
    let reply = reply.map(|bytes| Reply::decode(&bytes).unwrap());
    (reply, seen.get())
}

/// The Stop gave up with most of a second left, because it took the time of that
/// read for the time of the next one (032-996).
#[test]
#[ignore = "requires paired Node executables"]
fn a_long_read_that_moves_does_not_cost_a_registered_stop_its_answer() {
    let c = Case::new(Harness::Codex, REQUIRED, GATE);
    c.open("main");
    let (reply, reads) = after_a_long_read(&c);
    assert!(!matches!(reply.expect("a second read"), Reply::Miss));
    assert!(reads >= 2, "{reads}");
}

/// The same for the first Stop of a session, which opens its registration.
#[test]
#[ignore = "requires paired Node executables"]
fn a_long_read_that_moves_does_not_cost_a_first_stop_its_answer() {
    let c = Case::new(Harness::Codex, REQUIRED, GATE);
    let (reply, reads) = after_a_long_read(&c);
    let (text, id) = block(reply.expect("a second read"));
    assert!(id.is_none() && text.contains("1 pending."), "{text}");
    assert!(reads >= 2, "{reads}");
    assert_eq!(c.turn("main").unwrap().0.holds, 1);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_first_stop_whose_every_read_moves_ends_in_time_and_opens_nothing() {
    // The run never ends here. One that ends before the next Stop answers, as on a
    // slow Mac, leaves nothing to hold for.
    let c = Case::new(Harness::Codex, REQUIRED, GATE);
    let file = c.f.settings.root.join("x.test.mjs");
    let seen = comparisons(move |n| fs::write(&file, format!("{GATE}//{n}")).unwrap());
    let began = Instant::now();
    let mut hook = delayed(false);
    hook.harness = c.who;
    let reply = c.f.service.dispatch(
        Request::Hook {
            registration: c.id.clone(),
            root: c.f.settings.root.clone(),
            hook,
        },
        began + Duration::from_millis(1800),
    );
    BEFORE_CONFIRM.take();
    assert!(reply.is_err());
    assert!(began.elapsed() < Duration::from_millis(1850));
    assert!((2..=7).contains(&seen.get()), "{}", seen.get());
    assert!(c.turn("main").is_none());
    // The next Stop is still the first one.
    let (_, id) = block(c.request(delayed(false)));
    assert!(id.is_none());
    assert_eq!(c.turn("main").unwrap().0.holds, 1);
    fs::write(c.handle().temp().join("go"), "").unwrap();
}

/// Each run starts with the pool's answer. The owner looked for it every 25 ms.
#[test]
#[ignore = "requires paired Node executables"]
fn the_pools_answer_starts_each_run() {
    const RUNS: u64 = 4;
    let c = Case::configure(
        Harness::Codex,
        r#""baseline":{"onStart":"lookup-then-run-missing"},"runner":{"tierSize":1}"#,
        RED,
        |s| {
            for i in 1..RUNS {
                let text = format!("{RED}//{i}");
                fs::write(s.root.join(format!("{i}.test.mjs")), text).unwrap();
            }
        },
    );
    let h = c.handle();
    wait(|| {
        h.last()
            .is_ok_and(|o| o.notifications >= RUNS && !o.running && !o.pending)
    });
    assert!(h.answers() >= RUNS, "{}", h.answers());
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_answer_that_starts_nothing_writes_and_publishes_nothing() {
    let c = Case::new(Harness::Codex, REQUIRED, RED);
    c.wait_code();
    let h = c.handle();
    let before = h.fresh(end()).unwrap();
    let writes = || [0, 1, 2].map(|i| c.f.service.writers[i].stats().submitted);
    let (submitted, answers) = (writes(), h.answers());
    for n in 1..=20 {
        h.answered();
        wait(|| h.answers() == answers + n);
    }
    assert!(h.confirm(&before, end()).unwrap());
    assert_eq!(writes(), submitted);
}
