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
    let e = setup(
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
pub(super) fn release(t: &Scratch, path: &str) {
    fs::remove_file(gate(t, path)).unwrap();
}
/// The peer process of each run that was held, and its files.
pub(super) fn held(t: &Scratch) -> Vec<(String, String)> {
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
pub(super) fn kill(pid: &str) {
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
    assert_eq!(before.len(), 3, "`tierSize` slots of node:test, and Vitest");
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

/// A person who asks for the status sees every running file, with the kind of
/// its own tier. A hook still tells the settled files while one run settles
/// beside another.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn status_and_hooks_name_every_run_while_one_settles_beside_another() {
    use squeal_engine::assembly::Standing;
    let (t, mut w) = remote("remote-status", &["a.test.mjs", "v.spec.mjs"]);
    let settled = ["b.test.mjs", "c.test.mjs"];
    w.until("two runs", |w| {
        held(&t).len() == 2 && w.e.control().ready && settled.iter().all(|f| w.said(f) == [PASS])
    });
    let running = |w: &Watched| -> Vec<_> {
        w.e.status_view()
            .file_details()
            .filter(|f| f.tier.is_some())
            .map(|f| (f.file.path.to_owned(), f.tier.unwrap()))
            .collect()
    };
    let backlog = squeal_scheduler::Kind::Backlog;
    let mut both = running(&w);
    both.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(both[0], ("a.test.mjs".into(), backlog));
    assert_eq!(both[1].0, "v.spec.mjs");
    assert_eq!(both.len(), 2);
    assert!(!w.e.control().settling);
    // The lane holds its answer to the listing that judges the ended run.
    fs::write(t.0.join("hold-testFiles"), "").unwrap();
    release(&t, "a.test.mjs");
    w.until("settling", |w| w.e.control().standing == Standing::Yes);
    let c = w.e.control();
    assert!(c.settling && c.executing);
    let seen: Vec<_> = w.e.hook_view().files().filter(|f| f.current).collect();
    let mut seen: Vec<_> = seen.iter().map(|f| f.path).collect();
    seen.sort_unstable();
    assert_eq!(seen, settled);
    assert_eq!(running(&w).len(), 2, "its result is not written yet");
    fs::remove_file(t.0.join("hold-testFiles")).unwrap();
    w.until("ended", |w| w.said("a.test.mjs") == [PASS]);
    assert!(w.said("v.spec.mjs").is_empty());
    release(&t, "v.spec.mjs");
    w.settled();
    w.e.shutdown().unwrap();
}

/// One lane cannot connect again. The run in the other lane goes on, and the
/// lost file runs once its lane is back, while that run is still open.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_lane_that_stays_away_and_comes_back_beside_a_run() {
    let (t, mut w) = remote("remote-away", &["a.test.mjs", "v.spec.mjs"]);
    w.until("two runs", |w| {
        held(&t).len() == 2
            && ["b.test.mjs", "c.test.mjs"]
                .iter()
                .all(|f| w.said(f) == [PASS])
    });
    let vitest = held(&t)
        .into_iter()
        .find(|(_, f)| f == "v.spec.mjs")
        .unwrap()
        .0;
    fs::write(t.0.join("fail-pass"), "").unwrap();
    kill(&vitest);
    w.until("lost", |w| !w.said("v.spec.mjs").is_empty());
    assert_ne!(w.said("v.spec.mjs")[0].0, Decision::Accepted);
    let end = Instant::now() + Duration::from_millis(1500);
    w.until("away", |_| Instant::now() > end);
    assert!(w.said("a.test.mjs").is_empty(), "{:?}", w.batches);
    release(&t, "v.spec.mjs");
    fs::remove_file(t.0.join("fail-pass")).unwrap();
    // Not after the lane's own backoff, which is longer than a test.
    w.e.remote().unwrap().reach_now();
    w.until("back", |w| w.said("v.spec.mjs").last() == Some(&PASS));
    assert!(w.said("a.test.mjs").is_empty(), "{:?}", w.batches);
    release(&t, "a.test.mjs");
    w.settled();
    assert_eq!(w.said("a.test.mjs"), [PASS]);
    w.e.shutdown().unwrap();
}
