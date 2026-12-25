//! Rules 1, 4 and 5: where each file ran, and what a lost machine costs.
use super::*;
use crate::discovery::busy::alive;

/// Rule 4. The machine proves the first file of a run and is lost before the
/// second. This machine then runs both, so neither names the machine.
fn lost_within_a_run(files: Files) {
    let mut c = Case::new(files, entry("local"), 5, &[]);
    // The second file read this one with other bytes there: it is sent again.
    c.t.write("facts.txt", "1");
    c.edit_both(&[1]);
    c.mark("guest", r#"{"facts.txt":false}"#);
    c.mark(
        "reads",
        &format!(r#"{{"{}":{{"paths":["facts.txt"]}}}}"#, files[1]),
    );
    c.until("the run", |c| !c.opened().is_empty());
    assert_eq!(c.opened()[0].1, files.join(","), "one run of both files");
    // The next admission is that of the file that is sent again.
    c.mark("lose-admit", "");
    c.mark("fail-pass", "");
    c.release(1);
    c.until("both", |c| !c.runs.is_empty());
    assert_eq!(c.said(0), [HERE], "{:?}", c.batches());
    assert_eq!(c.said(1), [HERE], "{:?}", c.batches());
    c.e.shutdown().unwrap();
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn jest_lost_within_a_run_names_the_place_of_each_file() {
    lost_within_a_run(JEST);
}
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn pytest_lost_within_a_run_names_the_place_of_each_file() {
    lost_within_a_run(PYTEST);
}

/// Rule 4. The first file's run ended there before the machine was lost.
fn lost_between_two_runs(files: Files) {
    let mut c = Case::new(files, entry("local"), 1, &[]);
    c.hold(1);
    c.wake();
    c.until("the first", |c| {
        !c.said(0).is_empty() && !c.opened().is_empty()
    });
    let there = c.opened()[0].0;
    c.lose(there);
    // Pytest counts as another install after the loss, so the first file can run
    // here too, before the second or beside it.
    let of_second = |c: &Case| -> Vec<i64> {
        let opened = c.opened().into_iter();
        opened.filter(|o| o.1 == files[1]).map(|o| o.0).collect()
    };
    c.until("the second here", |c| of_second(c).len() == 2);
    assert_ne!(of_second(&c)[1], there);
    c.release(1);
    c.until("the second", |c| c.said(1).last() == Some(&HERE));
    assert_eq!(c.said(0)[0], THERE);
    c.e.shutdown().unwrap();
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn jest_lost_between_two_runs_names_the_place_of_each_file() {
    lost_between_two_runs(JEST);
}
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn pytest_lost_between_two_runs_names_the_place_of_each_file() {
    lost_between_two_runs(PYTEST);
}

/// Rule 4. One run has one file on each machine: the second read a file that
/// exists only there, so this machine runs it.
fn one_run_in_two_places(files: Files) {
    let mut c = Case::new(
        files,
        entry("local"),
        5,
        &[("read", "only-there.txt".into())],
    );
    c.edit_both(&[]);
    c.until("both", |c| !c.said(0).is_empty() && !c.said(1).is_empty());
    assert_eq!(c.runs.len(), 1, "{:?}", c.batches());
    assert_eq!(c.said(0), [THERE]);
    assert_eq!(c.said(1), [HERE]);
    c.e.shutdown().unwrap();
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_jest_run_in_two_places_names_both() {
    one_run_in_two_places(JEST);
}
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn a_pytest_run_in_two_places_names_both() {
    one_run_in_two_places(PYTEST);
}

/// Rule 5. Each runner has its own connection. The run whose connection is
/// lost comes back here, the other goes on there.
fn a_loss_costs_its_own_run(lost: usize) {
    let mut c = Case::new(BOTH, entry("local"), 5, &[]).two_runs();
    let kept = c.opener(1 - lost);
    c.lose(c.opener(lost));
    c.until("the lost run here", |c| c.opened().len() == 3);
    assert_eq!(c.opened()[2].1, BOTH[lost]);
    assert!(alive(kept) && c.runs.is_empty(), "{:?}", c.batches());
    c.release(lost);
    c.until("its result", |c| c.said(lost).last() == Some(&HERE));
    assert!(c.said(1 - lost).is_empty(), "{:?}", c.batches());
    c.release(1 - lost);
    c.until("the other", |c| !c.said(1 - lost).is_empty());
    assert_eq!(c.said(1 - lost)[0], THERE);
    c.e.shutdown().unwrap();
}
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn a_lost_jest_connection_leaves_the_pytest_run() {
    a_loss_costs_its_own_run(0);
}
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn a_lost_pytest_connection_leaves_the_jest_run() {
    a_loss_costs_its_own_run(1);
}

/// Rules 1, 4 and 5. The Python here is not the one the run was sent for: the
/// run does not start here, says why, and the files run again at new keys.
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn pytest_does_not_come_back_to_another_python() {
    let c = Case::new(BOTH, entry("local"), 5, &[]);
    let env = fs::read_to_string(c.t.0.join("py-env")).unwrap();
    let mut env = squeal_json::parse(&env).unwrap();
    if let Value::Object(env) = &mut env {
        env.insert("resolvedConfig", r#"{"hash":"another"}"#);
    }
    c.mark("py-env", &to_string(&env));
    let mut c = c.two_runs();
    c.lose(c.opener(1));
    c.until("its end", |c| !c.runs.is_empty());
    assert!(c.runs[0].raw.is_none() && c.runs[0].committed.end == End::Lost);
    assert_eq!(c.said(1), [(Decision::Stale, None, None)]);
    let why = c.e.status().last_loss.unwrap();
    assert!(why.contains("different pytest environment"), "{why}");
    let sent = c.runs[0].committed.files[0].key.clone();
    c.release(1);
    c.until("the file again", |c| c.said(1).last() == Some(&HERE));
    assert_ne!(c.runs.last().unwrap().committed.files[0].key, sent);
    assert!(c.said(0).is_empty(), "{:?}", c.batches());
    c.release(0);
    c.until("the other", |c| !c.said(0).is_empty());
    assert_eq!(c.said(0)[0], THERE);
    c.e.shutdown().unwrap();
}

/// A result that came back is current, and nothing runs it again. Pytest's is
/// judged by the Python here, not by the one it was sent for (032-733).
fn a_result_that_came_back_is_current(files: Files) {
    let mut c = fallen_back(files);
    c.release(0);
    c.until("its result", |c| !c.runs.is_empty());
    assert_eq!((c.said(0), c.said(1)), (vec![HERE], vec![HERE]));
    let idle = |c: &Case| c.e.control().ready && !c.e.status().running;
    c.until("a listing", idle);
    let end = Instant::now() + Duration::from_millis(1500);
    c.until("time", |_| Instant::now() > end);
    c.until("idle", idle);
    for f in c.e.status().files {
        assert!(f.current, "{f:?}");
        assert_eq!(f.phase, Some(squeal_scheduler::Phase::Settled));
        assert_eq!(f.known.unwrap().key, Some(f.key));
    }
    assert_eq!(c.runs.len(), 1, "{:?}", c.batches());
    c.e.shutdown().unwrap();
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_jest_result_that_came_back_is_current() {
    a_result_that_came_back_is_current(JEST);
}
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn a_pytest_result_that_came_back_is_current() {
    a_result_that_came_back_is_current(PYTEST);
}
