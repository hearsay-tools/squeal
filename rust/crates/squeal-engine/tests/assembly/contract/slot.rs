//! Rule 3, its cause: the scheduler never cuts work that has a slot, so a host
//! here that only takes a stop must have one (`Spec::lane`). Without it the cut
//! arrives at `Run::cancel`, which refuses it, and the host is lost. Not a rule
//! for another machine: routed Vitest has no slot on purpose.
use super::*;
use squeal_engine::outcomes::{Check, Known, Provenance, State};
use squeal_store::repos::TestFileRef;

/// Both files took 100 s before: too long for one run on one worker, and long
/// enough that the first gives way when somebody waits for the second, unless
/// it has a slot.
fn slow(t: &Scratch) -> Seed {
    let root = t.0.join("repo");
    let known = Known {
        key: None,
        run: Provenance {
            worktree: squeal_keys::files::worktree_id(root.to_str().unwrap()),
            run_id: "old-1".into(),
            revision: 0,
            commit: None,
            dirty: false,
        },
        recorded_at: 0,
        remote: None,
        states: vec![State {
            check: Check::File,
            outcome: Outcome::Pass,
            duration_ms: Some(100_000.),
            location: None,
            summary: None,
            fingerprint: None,
        }],
    };
    Seed {
        known: ["test_b.py", "test_c.py"]
            .map(|path| (TestFileRef::new("py", path), known.clone()))
            .into(),
        ..Seed::default()
    }
}

/// The scheduler has a reason to cut the held run, and does not.
#[track_caller]
fn not_cut(bed: &mut Bed, pid: i64) {
    let end = Instant::now() + Duration::from_millis(500);
    while Instant::now() < end {
        bed.goes_on();
        std::thread::sleep(Duration::from_millis(4));
    }
    assert!(alive(pid));
}

/// Somebody waits for a file while a long run of another one is under way.
/// This says that the held run has a slot, not how many files one takes or how
/// many run at once: the other file can wait, or run beside it.
fn a_waited_file_cuts_no_run(place: Place) {
    let project = Bed::project(place, r#"{"timeoutMs":null}"#, 1);
    let t = &project.0;
    fs::remove_file(t.0.join("repo/test_a.py")).unwrap();
    t.write("test_c.py", &python_file(t, "c"));
    fs::write(t.0.join("hold-c"), "").unwrap();
    let seed = slow(t);
    let mut bed = Bed::start(place, project, seed);
    let pid = bed.running("b");
    bed.until(|b| {
        b.goes_on();
        b.e.control().ready.then_some(())
    });
    // Somebody can wait for it only while it is not a part of the held run.
    let files = bed.e.status().files;
    let phase = |path| files.iter().find(|f| f.file.path == path).unwrap().phase;
    assert!(matches!(phase("test_b.py"), Some(Phase::Running(_))));
    assert_ne!(phase("test_c.py"), phase("test_b.py"));
    let waited = TestFileRef::new("py", "test_c.py");
    bed.e.request(&[waited], 3_600_000).unwrap();
    not_cut(&mut bed, pid);
    bed.release("b");
    bed.release("c");
    let run = bed.ended("test_b.py");
    assert_eq!(said(&run, "test_b.py"), passed(place, 2));
    bed.settled();
    bed.shutdown(&[pid]);
}
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn pytest_has_a_slot() {
    a_waited_file_cuts_no_run(Pytest);
}
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn container_has_a_slot() {
    a_waited_file_cuts_no_run(Container);
}

/// A command is the only file of its lane. What would cut its run is an edit of
/// the command, listed while a hold kept the engine from stopping the old run.
#[test]
fn process_has_a_slot() {
    let (mut bed, pid) = Bed::hold(Process);
    bed.e.hold_until(Some(u64::MAX));
    let before = bed.e.control().revision;
    bed.t.write("check.sh", "exit 0\n");
    bed.until(|b| {
        b.goes_on();
        let control = b.e.control();
        (control.ready && control.revision > before).then_some(())
    });
    // macOS can tell of the one write twice. The second word would be an edit
    // after the hold, and that stops the old run.
    if cfg!(target_os = "macos") {
        crate::late::told(&bed.t.0.join("repo"));
        not_cut(&mut bed, pid);
        assert!(bed.e.control().ready);
    }
    bed.e.hold_until(None);
    not_cut(&mut bed, pid);
    bed.release("b");
    let old = bed.ended("check.sh");
    assert_eq!(said(&old, "check.sh"), nothing(Decision::Stale));
    bed.settled();
    bed.shutdown(&[pid]);
}
