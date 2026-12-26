//! Rules 1 to 4: a cut of a run that is in the middle of a file.
use super::*;
use squeal_engine::assembly::CancelCause::{Backlog, StepDown, Stop, Supersession, Yield};

/// Rules 2 to 4. A cause that the host cannot take is refused and not sent as
/// a stop: the run goes on and its result counts, with no delivery stated.
fn refuses_a_policy_cut(place: Place) {
    let (mut bed, pid) = Bed::hold(place);
    let tier = bed.e.active_tier().unwrap().id;
    for cause in [Yield, Backlog, Supersession, StepDown] {
        let error = bed.e.cancel_with(cause).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::Unsupported, "{cause:?}");
    }
    assert_eq!(bed.e.active_tier().unwrap().id, tier);
    assert!(alive(pid));
    bed.release("b");
    let run = bed.ended(place.held());
    assert_eq!(run.committed.end, End::Completed, "{:?}", run.committed);
    assert_eq!(run.delivered, None);
    let tests = if place == Process { 1 } else { 2 };
    assert_eq!(said(&run, place.held()), passed(place, tests));
    assert!(bed.e.control().last_loss.is_none(), "{:?}", bed.e.status());
    bed.shutdown(&[pid]);
}
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn pytest_refuses_a_policy_cut() {
    refuses_a_policy_cut(Pytest);
}
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn container_refuses_a_policy_cut() {
    refuses_a_policy_cut(Container);
}
#[test]
fn process_refuses_a_policy_cut() {
    refuses_a_policy_cut(Process);
}

/// Rules 1 and 2. The file in the middle has no result, though a test of it
/// passed. It runs again, and only then has one.
fn a_stop_in_the_middle_of_a_file_is_no_pass(place: Place) {
    let (mut bed, pid) = Bed::hold(place);
    let held = place.held();
    assert!(bed.e.cancel_with(Stop).unwrap());
    let run = bed.ended(held);
    assert_eq!(run.committed.end, End::Cancelled, "{:?}", run.committed);
    assert_eq!(run.delivered, Some(Stop));
    assert_eq!(said(&run, held), nothing(Decision::Cancelled));
    assert!(!bed.current(held));
    until(|| !alive(pid));
    match place {
        // The file that ended before the cut keeps its result.
        Pytest | Container => assert_eq!(said(&run, "test_a.py"), passed(place, 1)),
        Process => (),
    }
    bed.release("b");
    bed.settled();
    bed.shutdown(&[pid]);
}
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn pytest_stop_in_the_middle_of_a_file_is_no_pass() {
    a_stop_in_the_middle_of_a_file_is_no_pass(Pytest);
}
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn container_stop_in_the_middle_of_a_file_is_no_pass() {
    a_stop_in_the_middle_of_a_file_is_no_pass(Container);
}
#[test]
fn process_stop_in_the_middle_of_a_file_is_no_pass() {
    a_stop_in_the_middle_of_a_file_is_no_pass(Process);
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn container_deadline_keeps_only_the_finished_file() {
    let project = Bed::project(Container, r#"{"timeoutMs":3000}"#, 5);
    let mut bed = Bed::start(Container, project, Seed::default());
    let pid = bed.running("b");
    let run = bed.ended("test_b.py");
    assert_eq!(run.committed.end, End::TimedOut, "{:?}", run.committed);
    assert_eq!(said(&run, "test_a.py"), passed(Container, 1));
    assert!(bed.current("test_a.py"));
    assert!(!bed.current("test_b.py"));
    bed.shutdown(&[pid]);
}
