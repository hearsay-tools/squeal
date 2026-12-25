//! Rules 1, 2, 3 and 6: a stop, a cut and a shutdown of a run that is there or
//! came back.
use super::*;
use crate::discovery::busy::alive;
use squeal_engine::assembly::CancelCause;
use squeal_scheduler::{Kind, Phase};
use std::{
    collections::{BTreeSet, HashMap},
    sync::{Mutex, mpsc},
};

/// Rules 1 and 2. The machine says whether it had the run when the stop came.
fn stopped_there(files: Files) {
    for delivered in [true, false] {
        let mut c = Case::new(
            files,
            entry("not-run"),
            5,
            &[("delivered", delivered.into())],
        );
        c.hold(0);
        c.wake();
        c.until("the run", |c| !c.opened().is_empty());
        assert!(c.e.cancel_with(CancelCause::Stop).unwrap());
        c.until("its end", |c| !c.runs.is_empty());
        let run = &c.runs[0];
        assert_eq!(run.delivered, delivered.then_some(CancelCause::Stop));
        let (end, said) = if delivered {
            (End::Cancelled, CUT)
        } else {
            (End::Completed, (Decision::Missing, None, None))
        };
        assert_eq!(run.committed.end, end);
        assert_eq!((c.said(0), c.said(1)), (vec![said], vec![said]));
        assert!(c.e.status().files.iter().all(|f| !f.current));
        c.e.shutdown().unwrap();
    }
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_stop_of_jest_there_says_whether_it_was_delivered() {
    stopped_there(JEST);
}
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn a_stop_of_pytest_there_says_whether_it_was_delivered() {
    stopped_there(PYTEST);
}

/// Rules 1 and 2. A stop reaches the process that has the run now.
fn stopped_in_a_fallback(files: Files) {
    let mut c = fallen_back(files);
    assert!(c.e.cancel_with(CancelCause::Stop).unwrap());
    c.until("its end", |c| !c.runs.is_empty());
    assert_eq!(c.runs[0].delivered, Some(CancelCause::Stop));
    assert_eq!(c.runs[0].committed.end, End::Cancelled);
    assert_eq!((c.said(0), c.said(1)), (vec![CUT], vec![CUT]));
    assert!(c.e.status().files.iter().all(|f| !f.current));
    c.e.shutdown().unwrap();
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_stop_reaches_jest_that_came_back() {
    stopped_in_a_fallback(JEST);
}
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn a_stop_reaches_pytest_that_came_back() {
    stopped_in_a_fallback(PYTEST);
}

/// Rule 6. A shutdown that ends within its deadline leaves no process, there
/// or here, no lease and no permit.
fn shut_down_there(files: Files) {
    let stack = object! {"stack"=>array!["b"],"whenFull"=>"wait","start"=>"on-demand"};
    let mut c = Case::new(files, stack, 5, &[]);
    c.hold(0);
    c.wake();
    c.until("the run there", |c| !c.opened().is_empty());
    assert_eq!(slots(&c.t), 1);
    nothing_stays(c, (0, 0));
}
/// An edit's run is here in itself, without a wait for a permit. A background
/// run is queued again and has one.
fn shut_down_here(files: Files) {
    nothing_stays(fallen_back(files), (0, 2));
    let mut c = Case::new(files, entry("local"), 5, &[]);
    c.hold(0);
    c.wake();
    c.until("the run there", |c| !c.opened().is_empty());
    c.lose(c.opened()[0].0);
    c.until("the run here", |c| c.opened().len() == 2);
    nothing_stays(c, (1, 0));
}
/// `permits`: the local and the unleased ones before the shutdown.
fn nothing_stays(c: Case, permits: (usize, usize)) {
    let (gate, calls) = (c.gate(0), c.calls());
    let Case {
        t, e, pool, seat, ..
    } = c;
    let held = |pool: &Capacity| (pool.usage().local, pool.usage().unleased);
    assert_eq!(held(&pool), permits);
    // Every line begins with the process that wrote it.
    let pids: BTreeSet<i64> = calls
        .lines()
        .filter_map(|l| l.split(' ').next()?.parse().ok())
        .collect();
    assert!(pids.iter().any(|&pid| alive(pid)), "{calls}");
    // A shutdown that waits for the run ends late, not never.
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(8));
        let _ = fs::remove_file(gate);
    });
    let start = Instant::now();
    e.shutdown().unwrap();
    assert!(start.elapsed() < Duration::from_secs(5));
    // The engine leaves its permits to the daemon, which gives up its seat next.
    drop(seat);
    assert_eq!(held(&pool), (0, 0));
    assert_eq!(slots(&t), 0);
    until(|| pids.iter().all(|&pid| !alive(pid)));
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_shutdown_leaves_nothing_of_a_jest_run_there() {
    shut_down_there(JEST);
}
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn a_shutdown_leaves_nothing_of_a_pytest_run_there() {
    shut_down_there(PYTEST);
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_shutdown_leaves_nothing_of_a_jest_run_that_came_back() {
    shut_down_here(JEST);
}
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn a_shutdown_leaves_nothing_of_a_pytest_run_that_came_back() {
    shut_down_here(PYTEST);
}

/// Rule 3. The scheduler cuts Vitest's run on the machine for a reason of its
/// own. The machine knows only a stop, so the cut arrives as one.
fn scheduler_cut(mut c: Case, edited: &[usize]) {
    let before = c.runs.len();
    c.until("the cut", |c| c.runs.len() > before);
    let run = &c.runs[before];
    assert_eq!(run.delivered, Some(CancelCause::Stop));
    let calls = c.calls();
    // The peer refuses every cancel but a stop.
    assert!(calls.lines().any(|l| l.ends_with(" cancel")), "{calls}");
    let batch = &run.committed;
    assert_eq!((batch.end, &batch.failure), (End::Cancelled, &None));
    assert!(batch.files.iter().any(|f| f.file.path == c.files[0]));
    for f in &batch.files {
        let moved = edited.iter().any(|&n| f.file.path == c.files[n]);
        let decision = if moved {
            Decision::Stale
        } else {
            Decision::Cancelled
        };
        assert_eq!(f.decision, decision, "{batch:?}");
        assert!(f.states.is_empty() && f.transitions.is_empty());
    }
    let control = c.e.control();
    assert!(control.last_loss.is_none() && control.problem.is_none());
    let status = c.e.status();
    let cut = status.files.iter().find(|f| f.file.path == c.files[0]);
    assert!(!cut.unwrap().current, "{status:?}");
    // The interrupted file is still owed, and passes once it runs whole.
    c.release(0);
    c.settled();
    assert_eq!(c.said(0).last(), Some(&THERE), "{:?}", c.batches());
    assert!(c.e.control().last_loss.is_none());
    c.e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_backlog_cut_reaches_routed_vitest_as_a_stop() {
    let mut c = Case::new(VITEST, entry("not-run"), 5, &[]);
    c.hold(0);
    c.wake();
    c.until("the run", |c| !c.opened().is_empty());
    assert_eq!(c.e.active_tier().unwrap().kind, Kind::Backlog);
    // Another file of the run, so the run is not replaced whole.
    c.edit(1);
    scheduler_cut(c, &[1]);
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_superseded_cut_reaches_routed_vitest_as_a_stop() {
    let mut c = Case::new(VITEST, entry("not-run"), 5, &[]);
    c.edit_both(&[0]);
    c.until("the edit's run", |c| !c.opened().is_empty());
    // One file after the other: the engine itself stops a run whose files are
    // all replaced at once.
    c.edit(1);
    let running = |c: &Case, n: usize| {
        let files = c.e.status().files;
        let file = files.iter().find(|f| f.file.path == c.files[n]).unwrap();
        matches!(file.phase, Some(Phase::Running(_)))
    };
    c.until("the first is replaced", |c| !running(c, 1));
    assert!(running(&c, 0) && c.runs.is_empty(), "{:?}", c.batches());
    c.edit(0);
    scheduler_cut(c, &[0, 1]);
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_yield_cut_reaches_routed_vitest_as_a_stop() {
    let mut c = Case::new(VITEST, entry("not-run"), 5, &[]);
    c.wake();
    c.until("a first pass", |c| !c.said(1).is_empty());
    c.settled();
    c.hold(0);
    c.edit(0);
    c.until("the edit's run", |c| !c.opened().is_empty());
    assert_eq!(c.e.active_tier().unwrap().kind, Kind::Edit);
    c.edit(1);
    // The run is far beyond its estimate, and a later edit waits for it.
    c.ahead += 60_000;
    scheduler_cut(c, &[1]);
}

/// Today's exception to rule 6 (032-729). A listing for a machine that is not
/// up yet may outlast the deadline: that is a line on stderr, and Ok.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_shutdown_leaves_a_slow_dormant_listing_and_says_ok_today() {
    let t = Scratch::new("listing");
    // An uncommitted file would wake the machine instead.
    let commit =
        "git add . && git -c user.name=Test -c user.email=test@example.com commit -qm base";
    let mut git = Command::new("/bin/sh");
    git.current_dir(t.0.join("repo")).args(["-c", commit]);
    assert!(git.status().unwrap().success());
    let dormant = object! {"target"=>"box","runners"=>"all","lanes"=>"all","environmentMode"=>"match-local","start"=>"on-demand","listWhenDormant"=>true,"diskCheck"=>object!{"enabled"=>false}};
    let mut e = setup(&t, dormant, single());
    let (reading, started) = mpsc::channel();
    let (release, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    e.dormant_walks(move |_| {
        reading.send(()).unwrap();
        // The store does not answer until the test says so.
        let _ = gate.lock().unwrap().recv_timeout(Duration::from_secs(10));
        reading.send(()).unwrap();
        Ok(HashMap::new())
    });
    until(|| {
        pump(&mut e, 0);
        started.try_recv().is_ok()
    });
    let start = Instant::now();
    e.shutdown().unwrap();
    assert!(start.elapsed() < Duration::from_secs(5));
    assert!(started.try_recv().is_err(), "the listing still reads");
    release.send(()).unwrap();
    started.recv_timeout(Duration::from_secs(5)).unwrap();
}
