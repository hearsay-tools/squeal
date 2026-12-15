use super::{env, script};
use squeal_remote::{registry::lock::locked, remote_setup::*};
use std::{
    fs,
    path::Path,
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

fn run(root: &Path, marks: &Path, path: &str, timeout_ms: u64) -> SetupAnswer {
    let mut streamed = String::new();
    let answer = run_setup(
        SetupPlace {
            env: &env(root),
            path,
            marks,
            output: &mut |s| streamed.push_str(s),
            timeout_ms: Some(timeout_ms),
            cancelled: None,
        },
        |path| locked(path, Duration::from_secs(5), None),
    )
    .unwrap();
    let units = streamed.encode_utf16().collect::<Vec<_>>();
    assert_eq!(
        answer.output.units().collect::<Vec<_>>(),
        units[units.len().saturating_sub(8000)..]
    );
    answer
}
#[test]
fn one_mark_across_worktrees_edits_and_reverts() {
    let tmp = tempfile::tempdir().unwrap();
    let a = tmp.path().join("one");
    let b = tmp.path().join("two");
    let marks = tmp.path().join("marks");
    for r in [&a, &b] {
        fs::create_dir(r).unwrap();
        script(r, "setup", "echo ready; pwd > ran");
    }
    let run = |r: &Path| run(r, &marks, "setup", SETUP_MS);
    let first = run(&a);
    assert!(first.ran);
    assert_eq!(first.output, "ready\n");
    assert_eq!(
        Path::new(fs::read_to_string(a.join("ran")).unwrap().trim())
            .canonicalize()
            .unwrap(),
        a.canonicalize().unwrap()
    );
    assert!(!run(&a).ran);
    assert!(!run(&b).ran);
    script(&b, "setup", "echo changed");
    assert_ne!(run(&b).sha256, first.sha256);
    assert_eq!(run(&a), first);
    script(&b, "setup", "echo one; echo two >&2; exit 3");
    let failed = run(&b);
    assert_eq!(
        setup_refusal("setup", "box", &failed),
        "remote.setup setup failed on box (exit code 3): one | two"
    );
    assert_eq!(run(&b), failed);
    assert!(!run(&a).ran);
    assert_eq!(
        fs::read_to_string(marks.join(SETUP_MARK)).unwrap(),
        format!("{}\nsetup\n", first.sha256.unwrap())
    );
    assert_eq!(fs::read_dir(marks).unwrap().count(), 1);
}
#[test]
fn setup_refusals_tail_and_aborted_or_overdue_groups() {
    let tmp = tempfile::tempdir().unwrap();
    let r = tmp.path();
    let m = r.join("marks");
    let go = |p: &str| run(r, &m, p, 250);
    assert_eq!(go("../out").failed.unwrap(), "a path that leaves the tree");
    assert_eq!(go("missing").failed.unwrap(), "no such file in the tree");
    fs::write(r.join("plain"), "echo hi").unwrap();
    let failure = go("plain").failed.unwrap().to_string();
    assert!(failure.contains("plain") && failure.contains("EACCES"));
    script(r, "end", "kill -TERM $$");
    assert_eq!(go("end").failed.unwrap(), "signal SIGTERM");
    script(r, "long", &format!("printf '😀{}'", "x".repeat(7999)));
    assert_eq!(go("long").output.units().next(), Some(0xde00));
    assert_eq!(
        last_lines(&"1\n2\n 3 \n4\r\n5\n6\n\n".into(), 5),
        "2 | 3 | 4 | 5 | 6"
    );
    script(
        r,
        "slow",
        "echo started; (sleep 0.6; echo survived > leaked) & exit 0",
    );
    let prior = fs::read(m.join(SETUP_MARK)).unwrap();
    let now = Instant::now();
    let slow = go("slow");
    assert_eq!(slow.output, "started\n");
    assert_eq!(slow.failed.unwrap(), "timed out after 0.25 s");
    assert!(now.elapsed() < Duration::from_secs(3));
    let abort = AtomicBool::new(true);
    let aborted = run_setup(
        SetupPlace {
            env: &env(r),
            path: "slow",
            marks: &m,
            output: &mut |_| {},
            timeout_ms: None,
            cancelled: Some(&abort),
        },
        |_| Ok(()),
    )
    .unwrap();
    assert!(!aborted.ran);
    std::thread::sleep(Duration::from_millis(450));
    assert!(!r.join("leaked").exists());
    assert_eq!(fs::read(m.join(SETUP_MARK)).unwrap(), prior);
}
