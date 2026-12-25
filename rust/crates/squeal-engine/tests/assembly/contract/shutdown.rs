//! Rule 6: a shutdown in the middle of a run leaves nothing.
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
