//! The Docker wrapper confirmed an exit. Only the files' evidence counts.
use super::*;

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn container_exit_after_a_finished_file_is_not_a_lost_host() {
    for (ending, code) in [
        ("os._exit(0)", 0),
        ("pytest.exit('no database', returncode=2)", 2),
        ("os._exit(86)", 86),
        (
            "squeal_pytest._write({'type':'session','exitstatus':1}); os._exit(1)",
            1,
        ),
    ] {
        let (t, reg) = Bed::project(Container, r#"{"timeoutMs":null}"#, 5);
        t.write(
            "test_b.py",
            &format!("import os, pytest, squeal_pytest\ndef test_b(): {ending}\n"),
        );
        let mut bed = Bed::start(Container, (t, reg), Seed::default());
        let run = bed.ended("test_b.py");
        assert_eq!(said(&run, "test_a.py"), passed(Container, 1), "{ending}");
        assert_eq!(said(&run, "test_b.py"), nothing(Decision::Missing));
        let reason = run.committed.failure.as_ref().unwrap().to_string_lossy();
        assert!(
            reason.contains(&format!("test_b.py (exit code {code}")),
            "{reason}"
        );
        bed.shutdown(&[]);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn container_exit_from_fixture_reports_the_crash() {
    let (t, reg) = Bed::project(Container, r#"{"timeoutMs":null}"#, 5);
    t.write("conftest.py", "import pytest\n@pytest.fixture(scope='session', autouse=True)\ndef db(): pytest.exit('no database', returncode=2)\n");
    let mut bed = Bed::start(Container, (t, reg), Seed::default());
    let run = bed.ended("test_b.py");
    assert_eq!(run.committed.end, End::Crashed);
    assert_eq!(said(&run, "test_a.py"), nothing(Decision::Unknown));
    assert_eq!(said(&run, "test_b.py"), nothing(Decision::Unknown));
    let reason = run.committed.failure.as_ref().unwrap().to_string_lossy();
    assert!(
        reason.contains("test_a.py, test_b.py (exit code 2"),
        "{reason}"
    );
    bed.shutdown(&[]);
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn container_exit_at_shutdown_keeps_both_finished_files() {
    for when in [
        "pytest_sessionfinish(session, exitstatus)",
        "pytest_unconfigure(config)",
    ] {
        let (t, reg) = Bed::project(Container, r#"{"timeoutMs":null}"#, 5);
        t.write("test_b.py", "def test_b(): pass\n");
        t.write(
            "conftest.py",
            &format!("import os\ndef {when}: os._exit(139)\n"),
        );
        let mut bed = Bed::start(Container, (t, reg), Seed::default());
        let run = bed.ended("test_b.py");
        for path in ["test_a.py", "test_b.py"] {
            assert_eq!(said(&run, path), passed(Container, 1), "{when}");
        }
        bed.shutdown(&[]);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn container_exit_without_the_launch_marker_never_certifies_results() {
    let (t, reg) = Bed::project(Container, r#"{"timeoutMs":null}"#, 5);
    t.write(
        "test_b.py",
        r#"import os
from pathlib import Path
def test_b():
    Path(os.environ['SQUEAL_PYTEST_EVENTS']).with_name('launched').unlink()
"#,
    );
    let mut bed = Bed::start(Container, (t, reg), Seed::default());
    let run = bed.ended("test_b.py");
    assert_eq!(run.committed.end, End::Crashed);
    assert!(!bed.current("test_a.py"));
    assert!(!bed.current("test_b.py"));
    bed.shutdown(&[]);
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn container_reports_the_collection_failure_once_and_keeps_the_finished_test() {
    let (t, reg) = Bed::project(Container, r#"{"timeoutMs":null}"#, 5);
    t.write("test_b.py", "raise ImportError('broken module')\n");
    // Reproduce two workers collecting the same files in the embedded
    // reporter. Only the controller and worker a report test_a's phases.
    t.write(
        "conftest.py",
        r#"import os, squeal_pytest
write = squeal_pytest._write
main = os.getpid()
a, b = main + 1, main + 2
for pid in (a, b):
    write({'type':'start','pid':pid})
def mirror(event):
    if event['type'] == 'collect':
        assert event['pid'] == main
        for pid in (a, b):
            write(dict(event, pid=pid))
        return
    if event['type'] == 'session':
        write(dict(event, pid=b))
    if event['type'] in ('phase', 'session', 'collected'):
        write(dict(event, pid=a))
    write(event)
squeal_pytest._write = mirror
"#,
    );
    let mut bed = Bed::start(Container, (t, reg), Seed::default());
    let run = bed.ended("test_b.py");
    assert_eq!(run.committed.end, End::Completed, "{:?}", run.committed);
    assert_eq!(said(&run, "test_a.py"), passed(Container, 1));
    assert_eq!(
        said(&run, "test_b.py"),
        Some((Decision::Accepted, vec![Outcome::Fail], Container.name()))
    );
    bed.shutdown(&[]);
}
