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

// Leave time for the interpreter to reach the held test even during a build.
const DEADLINE: &str = r#"{"timeoutMs":8000}"#;

fn wait_for_timeout(pid: i64) {
    // Let the host reach its own time limit before an engine step can
    // turn this into a cancellation by the outer tier deadline.
    until(|| {
        std::thread::sleep(Duration::from_millis(50));
        !alive(pid)
    });
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn pytest_deadline_keeps_only_the_finished_file() {
    for place in [Pytest, Container] {
        let (t, reg) = Bed::project(place, DEADLINE, 5);
        t.write("test_c.py", "");
        let mut bed = Bed::start(place, (t, reg), Seed::default());
        let pid = bed.running("b");
        wait_for_timeout(pid);
        let run = bed.ended("test_b.py");
        assert_eq!(run.committed.end, End::TimedOut, "{:?}", run.committed);
        assert_eq!(said(&run, "test_a.py"), passed(place, 1));
        assert!(bed.current("test_a.py"));
        assert!(!bed.current("test_b.py"));
        assert_eq!(said(&run, "test_c.py"), nothing(Decision::Cancelled));
        assert!(!bed.current("test_c.py"));
        bed.shutdown(&[pid]);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn container_stop_ignores_a_teardown_written_after_the_cut() {
    let (t, reg) = Bed::project(Container, r#"{"timeoutMs":null}"#, 5);
    // The stand-in Docker client and its payload both receive TERM. Let the
    // payload finish during the grace period, after the client was stopped.
    let docker = t.0.join("bin/docker");
    let wrapper = fs::read_to_string(&docker)
        .unwrap()
        .replace("set -eu", "set -eu\ntrap '' TERM");
    fs::write(docker, wrapper).unwrap();
    let script = python_file(&t, "b");
    t.write(
        "test_b.py",
        &format!(
            r#"{script}
import signal
signal.signal(signal.SIGTERM, lambda *_: (AT / 'hold-b').unlink())
"#
        ),
    );
    t.write(
        "conftest.py",
        &format!(
            r#"from pathlib import Path

def pytest_sessionfinish(session, exitstatus):
    Path({}).touch()
    session.exitstatus = 4  # this exit is also after the cut
"#,
            squeal_json::Value::from(t.0.join("late").to_str().unwrap())
        ),
    );
    let mut bed = Bed::start(Container, (t, reg), Seed::default());
    let pid = bed.running("b");
    assert!(bed.e.cancel_with(Stop).unwrap());
    let run = bed.ended("test_b.py");
    assert!(bed.t.0.join("late").exists());
    assert_eq!(said(&run, "test_b.py"), nothing(Decision::Cancelled));
    assert_eq!(said(&run, "test_a.py"), passed(Container, 1));
    bed.shutdown(&[pid]);
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn pytest_deadline_after_the_last_teardown_keeps_both_files() {
    let (t, reg) = Bed::project(Pytest, DEADLINE, 5);
    t.write(
        "conftest.py",
        "import time\ndef pytest_sessionfinish(session, exitstatus): time.sleep(60)\n",
    );
    let mut bed = Bed::start(Pytest, (t, reg), Seed::default());
    let pid = bed.running("b");
    bed.release("b");
    wait_for_timeout(pid);
    let run = bed.ended("test_b.py");
    assert_eq!(run.committed.end, End::TimedOut, "{:?}", run.committed);
    assert_eq!(said(&run, "test_a.py"), passed(Pytest, 1));
    assert_eq!(said(&run, "test_b.py"), passed(Pytest, 2));
    bed.shutdown(&[pid]);
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn pytest_failure_in_an_unfinished_file_does_not_cost_another_file() {
    for place in [Pytest, Container] {
        for end in [End::Completed, End::TimedOut, End::Cancelled] {
            let runner = if end == End::TimedOut {
                DEADLINE
            } else {
                r#"{"timeoutMs":null}"#
            };
            let (t, reg) = Bed::project(place, runner, 5);
            let body =
                python_file(&t, "b").replace("test_ends(): pass", "test_ends(): assert False");
            t.write("test_b.py", &body);
            let mut bed = Bed::start(place, (t, reg), Seed::default());
            let pid = bed.running("b");
            match end {
                End::TimedOut => wait_for_timeout(pid),
                End::Cancelled => assert!(bed.e.cancel_with(Stop).unwrap()),
                _ => assert!(signal(pid, "-KILL")),
            }
            let run = bed.ended("test_b.py");
            assert_eq!(run.committed.end, end, "{:?}", run.committed);
            assert_eq!(said(&run, "test_a.py"), passed(place, 1));
            assert!(said(&run, "test_b.py").unwrap().1.is_empty());
            assert!(!bed.current("test_b.py"));
            bed.shutdown(&[pid]);
        }
    }
}
