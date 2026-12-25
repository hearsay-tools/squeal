//! Rule 6. A shutdown in the middle of a run that ends within its deadline
//! leaves nothing. Past the deadline it returns an error, and the reaper
//! finishes the cleanup (`drain_workers`).
use super::*;

fn a_shutdown_leaves_nothing(place: Place) {
    let (bed, pid) = Bed::hold(place);
    assert!(bed.e.control().executing && alive(pid));
    assert_eq!(bed.t.0.join("live").exists(), place == Container);
    assert_ne!(names(&bed.t), bed.temp, "the run has scratch");
    bed.shutdown(&[pid]);
}
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn pytest_shutdown_leaves_nothing() {
    a_shutdown_leaves_nothing(Pytest);
}
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn container_shutdown_leaves_nothing() {
    a_shutdown_leaves_nothing(Container);
}
#[test]
fn process_shutdown_leaves_nothing() {
    a_shutdown_leaves_nothing(Process);
}

/// The command ignores TERM and is killed 250 ms later, after the deadline. A
/// container's cleanup that takes longer is `container::lifetime`,
/// `shutdown_retains_cleanup_past_deadline`.
#[test]
fn process_that_outlasts_the_deadline_is_reaped() {
    let (t, mut reg) = Bed::project(Process, r#"{"timeoutMs":null}"#, 1);
    reg.close_timeout = Duration::from_millis(50);
    let mut bed = Bed::start(Process, (t, reg), Seed::default());
    let pid = bed.running("b");
    let Bed { e, t, temp, .. } = bed;
    let error = e.shutdown().unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::TimedOut, "{error}");
    until(|| !alive(pid) && names(&t) == temp);
}
