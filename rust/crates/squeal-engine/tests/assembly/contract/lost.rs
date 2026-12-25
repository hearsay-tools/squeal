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
        _ => (End::Crashed, Decision::Unknown),
    };
    assert_eq!(run.committed.end, end, "{:?}", run.committed);
    assert_eq!(said(&run, held), nothing(decision));
    assert!(!bed.current(held));
    if place != Process {
        // Today the file that ended before the loss has no result either.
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
