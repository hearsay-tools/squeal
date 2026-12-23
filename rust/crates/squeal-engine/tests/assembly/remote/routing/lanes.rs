//! 032-551: a remote machine runs the lanes and slots of one worktree at once,
//! and is asked for a new listing meanwhile.
use super::*;
use crate::lanes::{FAIL, PASS, Watched, both};

const FILES: [&str; 4] = ["a.test.mjs", "b.test.mjs", "c.test.mjs", "v.spec.mjs"];

/// The peer's node:test and Vitest lanes. The runs of `held` wait there.
fn remote(name: &str, held: &[&str]) -> (Scratch, Watched) {
    let t = both(name, r#","runner":{"tierSize":2}"#);
    for path in FILES {
        t.write(path, "export default 1;");
    }
    for path in held {
        fs::write(gate(&t, path), "").unwrap();
    }
    let mut e = setup(
        &t,
        lane("box", "not-run"),
        object! {"split"=>true,"files"=>FILES.iter().map(|f| Value::from(*f)).collect::<Vec<_>>()},
    );
    e.wake_remote(true).unwrap();
    (t, Watched::new(e))
}
fn gate(t: &Scratch, path: &str) -> std::path::PathBuf {
    t.0.join(format!("hold-run-{path}"))
}
fn release(t: &Scratch, path: &str) {
    fs::remove_file(gate(t, path)).unwrap();
}
/// The peer process of each run that was held, and its files.
fn held(t: &Scratch) -> Vec<(String, String)> {
    let calls = fs::read_to_string(t.0.join("calls")).unwrap_or_default();
    calls
        .lines()
        .filter_map(|l| l.split_once(" open "))
        .map(|(pid, files)| (pid.into(), files.into()))
        .collect()
}
fn edit(t: &Scratch, path: &str) {
    fs::write(t.0.join("fails"), path).unwrap();
    t.write(path, "export default 2;");
}
fn kill(pid: &str) {
    let mut kill = std::process::Command::new("/bin/kill");
    assert!(kill.args(["-9", pid]).status().unwrap().success());
}

/// Outcomes 1 to 3 at once: two slots and another lane hold a run each, and
/// the edit of a fourth file is listed and run beside all of them.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_meanwhile_runs_beside_two_slots_and_another_lane() {
    let (t, mut w) = remote("remote-lanes", &["a.test.mjs", "b.test.mjs", "v.spec.mjs"]);
    w.until("three runs", |_| held(&t).len() == 3);
    let before: Vec<_> = w.e.active_tiers().map(|t| t.id).collect();
    assert_eq!(before.len(), 3);
    assert!(w.batches.is_empty());
    edit(&t, "c.test.mjs");
    w.until("the edit", |w| !w.said("c.test.mjs").is_empty());
    assert_eq!(w.said("c.test.mjs"), [FAIL]);
    assert_eq!(w.batches.len(), 1);
    let open: Vec<_> = w.e.active_tiers().map(|t| t.id).collect();
    assert_eq!(open, before);
    // They end in another order than they began.
    for path in ["v.spec.mjs", "b.test.mjs", "a.test.mjs"] {
        release(&t, path);
        w.until("ended", |w| !w.said(path).is_empty());
        assert_eq!(w.said(path), [PASS]);
    }
    w.settled();
    assert_eq!(w.batches.len(), 4);
    let calls = fs::read_to_string(t.0.join("calls")).unwrap();
    assert_eq!(calls.matches(" start ").count(), 2, "{calls}");
    w.e.shutdown().unwrap();
}

/// The two slots share a connection, the Vitest lane has its own.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_connection_lost_while_three_run_loses_only_its_own() {
    for lost in ["a.test.mjs", "v.spec.mjs"] {
        let names = ["a.test.mjs", "b.test.mjs", "v.spec.mjs"];
        let (t, mut w) = remote("remote-lost", &names);
        w.until("three runs", |_| held(&t).len() == 3);
        let first = held(&t);
        let pid = &first.iter().find(|(_, f)| f == lost).unwrap().0;
        let own = first.iter().filter(|(p, _)| p == pid).count();
        assert_eq!(own, if lost == "a.test.mjs" { 2 } else { 1 });
        kill(pid);
        // The lane connects once more within the same runs.
        w.until("again", |_| held(&t).len() == 3 + own);
        assert!(w.batches.is_empty(), "{:?}", w.batches);
        for path in names {
            release(&t, path);
        }
        w.settled();
        for path in names {
            assert_eq!(w.said(path), [PASS], "{lost}");
        }
        w.e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_stop_and_a_shutdown_while_three_run() {
    let names = ["a.test.mjs", "b.test.mjs", "v.spec.mjs"];
    let (t, mut w) = remote("remote-stop", &names);
    w.until("three runs", |_| held(&t).len() == 3);
    w.e.hold_until(Some(u64::MAX));
    w.e.cancel().unwrap();
    w.until("stopped", |w| w.e.active_tiers().count() == 0);
    assert_eq!(w.batches.len(), 3, "{:?}", w.batches);
    assert!(w.batches.iter().all(|b| b.end == End::Cancelled));
    w.once();
    // The same files run again, and the engine ends during those runs.
    w.e.hold_until(None);
    w.until("again", |_| held(&t).len() == 6);
    let started = Instant::now();
    w.e.shutdown().unwrap();
    assert!(started.elapsed() < Duration::from_secs(5));
}
