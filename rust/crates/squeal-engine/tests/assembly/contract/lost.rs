//! Rules 1 and 5: the process that runs the tests dies in the middle of a file.
use super::*;

/// The unfinished file has no pass. A command in a lane of its own goes on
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
    // A confirmed payload exit is a report, not a lost Docker host.
    let (end, decision) = match place {
        Container | Pytest => (End::Completed, Decision::Missing),
        Process => (End::Crashed, Decision::Unknown),
    };
    assert_eq!(run.committed.end, end, "{:?}", run.committed);
    assert_eq!(said(&run, held), nothing(decision));
    assert!(!bed.current(held));
    if place != Process {
        assert_eq!(said(&run, "test_a.py"), passed(place, 1));
        assert!(bed.current("test_a.py"));
        let reason = run.committed.failure.as_ref().unwrap().to_string_lossy();
        assert!(
            reason.contains("test_b.py") && !reason.contains("test_a.py"),
            "{reason}"
        );
    }
    let loss = bed.e.control().last_loss.map(str::to_owned);
    assert!(loss.is_none(), "{loss:?}");
    assert!(said(&run, "gate.sh").is_none() && alive(gate));
    bed.release("b");
    bed.release("gate");
    let beside = bed.ended("gate.sh");
    assert_eq!(beside.committed.end, End::Completed);
    assert_eq!(said(&beside, "gate.sh"), passed(Process, 1));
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
    for place in [Pytest, Container] {
        let (t, reg) = Bed::project(place, r#"{"timeoutMs":null}"#, 5);
        t.write(
            "test_a.py",
            "import helper\ndef test_a(): assert helper.ok\n",
        );
        t.write("helper.py", "ok = True\n");
        let mut bed = Bed::start(place, (t, reg), Seed::default());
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
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn pytest_dies_in_fixture_teardown() {
    for place in [Pytest, Container] {
        for scope in ["module", "session"] {
            let (t, reg) = Bed::project(place, r#"{"timeoutMs":null}"#, 5);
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
            let mut bed = Bed::start(place, (t, reg), Seed::default());
            let run = bed.ended("test_b.py");
            let reason = run.committed.failure.as_ref().unwrap().to_string_lossy();
            assert!(reason.contains("exit code 17"), "{reason}");
            assert!(said(&run, "test_b.py").unwrap().1.is_empty());
            // Module teardown is part of A's last test; session teardown is part of B's.
            let expected = if scope == "module" {
                nothing(Decision::Unknown)
            } else {
                passed(place, 1)
            };
            assert_eq!(said(&run, "test_a.py"), expected, "{scope}");
            bed.shutdown(&[]);
        }
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn pytest_unassigned_failure_or_refusal_invalidates_even_finished_files() {
    for place in [Pytest, Container] {
        for (event, code) in [
            ("{'type':'start','pid':999}", 17), // another reporter, e.g. xdist
            (
                "{'type':'collect','outcome':'failed','path':'/elsewhere'}",
                17,
            ),
            ("{'type':'refused','flags':['--lf']}", 17),
            ("{}", 3),
            ("{}", 4),
        ] {
            let (t, reg) = Bed::project(place, r#"{"timeoutMs":null}"#, 5);
            t.write("test_b.py", &format!("import os, squeal_pytest\ndef test_b():\n    squeal_pytest._write({event})\n    os._exit({code})\n"));
            let mut bed = Bed::start(place, (t, reg), Seed::default());
            let run = bed.ended("test_b.py");
            assert_eq!(run.committed.end, End::Crashed, "{:?}", run.committed);
            assert_eq!(said(&run, "test_a.py"), nothing(Decision::Unknown));
            if event.contains("--lf") {
                let reason = run.committed.failure.as_ref().unwrap().to_string_lossy();
                assert!(reason.contains("--lf"), "{reason}");
            }
            bed.shutdown(&[]);
        }
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn container_exit_one_with_no_failure_after_all_teardowns_is_a_crash() {
    let (t, reg) = Bed::project(Container, r#"{"timeoutMs":null}"#, 5);
    t.write("test_b.py", "def test_b(): pass\n");
    t.write(
        "conftest.py",
        "import os\ndef pytest_sessionfinish(session, exitstatus): os._exit(1)\n",
    );
    let mut bed = Bed::start(Container, (t, reg), Seed::default());
    let run = bed.ended("test_b.py");
    assert_eq!(run.committed.end, End::Crashed, "{:?}", run.committed);
    assert!(!bed.current("test_a.py"));
    bed.shutdown(&[]);
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn container_accepts_only_whole_multi_reporter_runs() {
    for (ending, shutdown, expected) in [
        ("pass", false, End::Completed),
        ("assert False", false, End::Completed),
        // Both workers finish, but the controller drops the final teardown.
        ("squeal_pytest.torn = True", false, End::Crashed),
        // Both workers can report teardowns without a final session.
        ("pass", true, End::Crashed),
        // A worker's session record does not finish another worker's test,
        // even with a successful exit.
        (
            "squeal_pytest._write({'type':'session','exitstatus':0}); os._exit(0)",
            false,
            End::Crashed,
        ),
        (
            "squeal_pytest._write({'type':'session','exitstatus':0}); os._exit(1)",
            false,
            End::Crashed,
        ),
    ] {
        let (t, reg) = Bed::project(Container, r#"{"timeoutMs":null}"#, 5);
        if shutdown {
            t.write(
                "conftest.py",
                "import os\ndef pytest_sessionfinish(session, exitstatus): os._exit(0)\n",
            );
        }
        t.write(
            "test_b.py",
            &format!(
                r#"import os, squeal_pytest
# Docker pytest 9.2, xdist 3.8, -n2: three starts and sessions, two
# collections, one worker and the controller reporting each phase.
write = squeal_pytest._write
a, b = os.getpid() + 1, os.getpid() + 2
for pid in (a, b):
    write({{'type':'start','pid':pid}})
def mirror(event):
    write(event)
    if event['type'] in ('phase', 'session'):
        assert event['pid'] == os.getpid()
        if event.get('when') == 'teardown' and getattr(squeal_pytest, 'torn', False):
            return
        worker = a if 'test_a.py' in event.get('nodeid', '') else b
        write(dict(event, pid=worker))
        if worker == a and event.get('when') == 'teardown':
            write({{'type':'session','pid':a,'exitstatus':0}})
    elif event['type'] == 'collected':
        write(event)
squeal_pytest._write = mirror
def test_b(): {ending}
"#
            ),
        );
        let mut bed = Bed::start(Container, (t, reg), Seed::default());
        let run = bed.ended("test_b.py");
        assert_eq!(run.committed.end, expected, "{:?}", run.committed);
        assert_eq!(bed.current("test_a.py"), expected == End::Completed);
        assert_eq!(bed.current("test_b.py"), expected == End::Completed);
        bed.shutdown(&[]);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn pytest_empty_files_either_side_of_a_kill_need_a_session() {
    for place in [Pytest, Container] {
        let (t, reg) = Bed::project(place, r#"{"timeoutMs":null}"#, 5);
        // Both empty files are collected, but neither has a final session record.
        t.write("test_aa.py", "");
        t.write("test_c.py", "");
        let mut bed = Bed::start(place, (t, reg), Seed::default());
        let pid = bed.running("b");
        assert!(signal(pid, "-KILL"));
        let run = bed.ended("test_b.py");
        assert_eq!(said(&run, "test_a.py"), passed(place, 1));
        let reason = run.committed.failure.as_ref().unwrap().to_string_lossy();
        for path in ["test_aa.py", "test_b.py", "test_c.py"] {
            assert_eq!(said(&run, path), nothing(Decision::Missing), "{path}");
            assert!(!bed.current(path));
            assert!(reason.contains(path), "{reason}");
        }
        bed.shutdown(&[pid]);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn pytest_empty_files_in_a_finished_session_pass() {
    for place in [Pytest, Container] {
        for all_empty in [false, true] {
            let (t, reg) = Bed::project(place, r#"{"timeoutMs":null}"#, 5);
            t.write("test_b.py", "");
            if all_empty {
                t.write("test_a.py", "");
            }
            let mut bed = Bed::start(place, (t, reg), Seed::default());
            let run = bed.ended("test_b.py");
            assert_eq!(
                said(&run, "test_b.py"),
                passed(place, 0),
                "{place:?}, {all_empty}"
            );
            assert!(bed.current("test_b.py"));
            bed.shutdown(&[]);
        }
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn container_exit_five_needs_every_file_to_be_empty() {
    for (a, hook, b) in [
        // B is empty, but A's test was silently removed or explicitly deselected.
        ("def test_a(): assert False", "items.clear()", ""),
        (
            "def test_a(): assert False",
            "config.hook.pytest_deselected(items=items); items.clear()",
            "",
        ),
        // Exit 5 without a finished session contradicts A's recorded result.
        (
            "def test_a(): pass",
            "pass",
            "import os\ndef test_b(): os._exit(5)",
        ),
    ] {
        let (t, reg) = Bed::project(Container, r#"{"timeoutMs":null}"#, 5);
        t.write("test_a.py", a);
        t.write("test_b.py", b);
        t.write(
            "conftest.py",
            &format!("def pytest_collection_modifyitems(config, items): {hook}\n"),
        );
        let mut bed = Bed::start(Container, (t, reg), Seed::default());
        let run = bed.ended("test_b.py");
        for path in ["test_a.py", "test_b.py"] {
            assert!(said(&run, path).unwrap().1.is_empty(), "{hook}: {path}");
            assert!(!bed.current(path));
        }
        bed.shutdown(&[]);
    }
}
