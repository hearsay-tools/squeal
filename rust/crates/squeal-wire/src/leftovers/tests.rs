use super::*;
use std::process::{Child, Command, Stdio};

struct Started(Child);
impl Started {
    fn new(mark: &str, script: &str) -> Self {
        let mut c = Command::new("/bin/sh");
        c.env_clear().env(VARIABLE, mark).args(["-c", script]);
        c.stdout(Stdio::piped());
        let mut child = Self(c.spawn().unwrap());
        // It has set its traps.
        let mut ready = [0; 6];
        let out = child.0.stdout.as_mut().unwrap();
        std::io::Read::read_exact(out, &mut ready).unwrap();
        child
    }
    fn signal(&mut self) -> Option<i32> {
        std::os::unix::process::ExitStatusExt::signal(&self.0.try_wait().unwrap()?)
    }
}
impl Drop for Started {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
const PLAIN: &str = "echo ready; exec /bin/sleep 60";
const DEAF: &str = "trap '' TERM; echo ready; exec /bin/sleep 60";

fn mark(run: &str) -> Mark {
    Mark::of_run(Path::new("/some/tree"), "node-test", run)
}

#[test]
fn only_the_processes_of_exactly_this_run_end() {
    let one = mark("1");
    let mut own = Started::new(one.value(), PLAIN);
    let others = [
        mark("12").value().to_owned(),
        Mark::of_run(Path::new("/some/other"), "node-test", "1").0,
        Mark::of_run(Path::new("/some/tree"), "jest", "1").0,
        Mark::of_host(Path::new("/some/tree"), "node-test", 1).0,
        one.value().replace("native-", "native-1"),
        String::new(),
    ];
    let mut others = others.map(|m| Started::new(&m, PLAIN));
    one.end(&AtomicBool::new(false));
    assert_eq!(own.signal(), Some(libc::SIGTERM));
    assert!(others.iter_mut().all(|o| o.signal().is_none()));
}

#[test]
fn a_process_that_does_not_mind_term_is_killed() {
    for (run, now) in [("deaf", false), ("deaf at once", true)] {
        let mut deaf = Started::new(mark(run).value(), DEAF);
        let start = Instant::now();
        mark(run).end(&AtomicBool::new(now));
        assert_eq!(deaf.signal(), Some(libc::SIGKILL));
        assert_eq!(start.elapsed() >= GRACE, !now, "{:?}", start.elapsed());
    }
}

/// A supervisor starts its server again, or a server its next worker.
#[test]
fn what_starts_while_the_others_end_is_ended_too() {
    let again = mark("again");
    let script =
        "trap '/bin/sleep 61 & exit 0' TERM; echo ready; while :; do /bin/sleep 0.01; done";
    let mut first = Started::new(again.value(), script);
    again.end(&AtomicBool::new(false));
    assert!(first.0.try_wait().unwrap().is_some());
    let left = carriers(&|m: &str, _| m == again.value());
    assert!(left.is_empty());
}

#[test]
fn a_mark_belongs_to_a_dead_daemon_only_by_pid_and_start() {
    let tree = tree(Path::new("/some/tree"));
    let of = |name: &str| orphaned(&format!("{name}-{tree}:jest#1"), &tree);
    let own = this_daemon();
    assert_eq!(of(own), Some(false));
    assert_eq!(
        of(&format!("{own}0")),
        Some(true),
        "its pid was given again"
    );
    assert_eq!(
        of(&format!("native-{}-0", i32::MAX)),
        Some(false),
        "unknown"
    );
    let host = format!("native-{}-7-{tree}.3:vitest", i32::MAX);
    assert_eq!(orphaned(&host, &tree), Some(true));
    assert_eq!(orphaned(&host, "0123456789abcdef"), Some(false));
    for foreign in ["", "native-", "0b7a43f2-1-2-3:vitest"] {
        assert_ne!(orphaned(foreign, &tree), Some(true));
    }
}
