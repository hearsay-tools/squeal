//! Rules 1 and 5: the process that runs the tests dies in the middle of a file.
use super::*;

/// Its own run has no pass. A command beside it, in a lane of its own, goes on
/// and its result counts.
fn a_lost_process_costs_only_its_own_run(place: Place) {
    let (t, mut reg) = Bed::project(place, r#"{"timeoutMs":null}"#, 5);
    t.write("gate.sh", &shell_file(&t, "gate"));
    fs::write(t.0.join("hold-gate"), "").unwrap();
    reg.processes.push(command("gate", "gate.sh"));
    let mut bed = Bed::start(place, (t, reg), Seed::default());
    let (gate, pid) = (bed.running("gate"), bed.running("b"));
    let held = place.held();
    assert!(signal(pid, "-KILL"));
    let run = bed.ended(held);
    assert_eq!(run.delivered, None, "nobody cut it");
    // The process is the host in a container only: the engine starts that one
    // again. A pytest or a command that dies is a report of its host.
    let (end, decision) = match place {
        Container => (End::Lost, Decision::Stale),
        Pytest => (End::Completed, Decision::Missing),
        Process => (End::Crashed, Decision::Unknown),
    };
    assert_eq!(run.committed.end, end, "{:?}", run.committed);
    assert_eq!(said(&run, held), nothing(decision));
    assert!(!bed.current(held));
    if place == Pytest {
        assert_eq!(said(&run, "test_a.py"), passed(place, 1));
        assert!(bed.current("test_a.py"));
        let reason = run.committed.failure.as_ref().unwrap().to_string_lossy();
        assert!(
            reason.contains("test_b.py") && !reason.contains("test_a.py"),
            "{reason}"
        );
    } else if place == Container {
        assert_eq!(said(&run, "test_a.py"), nothing(decision));
    }
    let loss = bed.e.control().last_loss.map(str::to_owned);
    assert_eq!(loss.is_some(), place == Container, "{loss:?}");
    assert!(said(&run, "gate.sh").is_none() && alive(gate));
    bed.release("b");
    bed.release("gate");
    let beside = bed.ended("gate.sh");
    assert_eq!(beside.committed.end, End::Completed);
    assert_eq!(said(&beside, "gate.sh"), passed(Process, 1));
    if place == Container {
        bed.settled();
    }
    bed.shutdown(&[pid, gate]);
}
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn pytest_lost_process_costs_only_its_own_run() {
    a_lost_process_costs_only_its_own_run(Pytest);
}
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn container_lost_process_costs_only_its_own_run() {
    a_lost_process_costs_only_its_own_run(Container);
}
#[test]
fn process_lost_process_costs_only_its_own_run() {
    a_lost_process_costs_only_its_own_run(Process);
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn pytest_finished_files_still_need_their_inputs() {
    let (t, reg) = Bed::project(Pytest, r#"{"timeoutMs":null}"#, 5);
    t.write(
        "test_a.py",
        "import helper\ndef test_a(): assert helper.ok\n",
    );
    t.write("helper.py", "ok = True\n");
    let mut bed = Bed::start(Pytest, (t, reg), Seed::default());
    let pid = bed.running("b");
    bed.t.write("helper.py", "ok = False\n");
    assert!(signal(pid, "-KILL"));
    let run = bed.ended("test_b.py");
    let file = run
        .file(&squeal_store::repos::TestFileRef::new("py", "test_a.py"))
        .unwrap();
    assert!(
        file.completed && file.observed.contains(&"helper.py"),
        "{file:?}"
    );
    assert!(said(&run, "test_a.py").unwrap().1.is_empty());
    assert!(!bed.current("test_a.py"));
    bed.shutdown(&[pid]);
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn pytest_dies_in_fixture_teardown() {
    for scope in ["module", "session"] {
        let (t, reg) = Bed::project(Pytest, r#"{"timeoutMs":null}"#, 5);
        t.write("test_b.py", "def test_b(): pass\n");
        t.write(
            "conftest.py",
            &format!(
                r#"import os, pytest
@pytest.fixture(scope='{scope}', autouse=True)
def dies():
    yield
    os._exit(17)
"#
            ),
        );
        let mut bed = Bed::start(Pytest, (t, reg), Seed::default());
        let run = bed.ended("test_b.py");
        let reason = run.committed.failure.as_ref().unwrap().to_string_lossy();
        assert!(reason.contains("exit code 17"), "{reason}");
        assert!(said(&run, "test_b.py").unwrap().1.is_empty());
        // Module teardown is part of A's last test; session teardown is part of B's.
        let expected = if scope == "module" {
            nothing(Decision::Unknown)
        } else {
            passed(Pytest, 1)
        };
        assert_eq!(said(&run, "test_a.py"), expected, "{scope}");
        bed.shutdown(&[]);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn pytest_unassigned_failure_or_refusal_invalidates_even_finished_files() {
    for event in [
        r#"{'type':'collect','outcome':'failed','path':'/elsewhere'}"#,
        r#"{'type':'refused','flags':['--lf']}"#,
    ] {
        let (t, reg) = Bed::project(Pytest, r#"{"timeoutMs":null}"#, 5);
        t.write("test_b.py", &format!("import os, squeal_pytest\ndef test_b():\n    squeal_pytest._write({event})\n    os._exit(17)\n"));
        let mut bed = Bed::start(Pytest, (t, reg), Seed::default());
        let run = bed.ended("test_b.py");
        assert_eq!(run.committed.end, End::Crashed, "{:?}", run.committed);
        assert_eq!(said(&run, "test_a.py"), nothing(Decision::Unknown));
        bed.shutdown(&[]);
    }
}
