//! Real node:test work under the host's limits from the first turn: a user
//! cap of two host slots under a clone limit of four, both permits held by
//! another process, then released. The cap comes from the real settings
//! read (403) through the hosted resolver (410): a plain file, and a large,
//! deep `hostSlots: 2.0` file whose first `capacity` says 7. Controls: a
//! truncated copy of that file is the defaults and runs past the held
//! permits; an unsafe file runs nothing even with every permit free.
use super::joined::{Unsafe, refused_by_reader};
use super::*;
use crate::engine::wait;
use squeal_presence::host::read_record;

const FILES: [&str; 4] = ["a", "b", "c", "d"];

/// Four gated node:test files with a lookup-then-run-missing baseline: the
/// first planning turn asks for Backlog work.
fn gated(gate: &Path) -> Repo {
    // A plain temporary path: its Debug quoting is a valid JS string.
    let gate = format!("{:?}", gate.to_str().unwrap());
    Repo::init(|root| {
        let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
        let policy = format!(
            r#"{{"baseline":{{"onStart":"lookup-then-run-missing"}},
              "nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],
              "coverage":{{"enabled":false}}}}"#
        );
        fs::write(root.join("squeal.config.json"), policy).unwrap();
        fs::create_dir(root.join("node_modules")).unwrap();
        fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
        let test = format!(
            r#"import test from 'node:test';
import {{existsSync,appendFileSync}} from 'node:fs';
import {{setTimeout}} from 'node:timers/promises';
const gate={gate};
test('works',async()=>{{
 appendFileSync(gate+'/starts','x');
 const end=Date.now()+30000;
 while(!existsSync(gate+'/go')){{if(Date.now()>end)throw Error('test gate');await setTimeout(10)}}
}});"#
        );
        for name in FILES {
            fs::write(root.join(format!("{name}.test.mjs")), &test).unwrap();
        }
    })
}

fn starts(gate: &Path) -> usize {
    fs::read(gate.join("starts")).map_or(0, |b| b.len())
}

/// A valid file stable reads as `hostSlots: 2`: a 2 MiB string, an unknown
/// array 100,000 deep, and a duplicate `capacity` whose last one wins.
fn large_deep() -> String {
    const DEPTH: usize = 100_000;
    format!(
        r#"{{"capacity":{{"hostSlots":7}},"pad":"{}","deep":{}{},"capacity":{{"hostSlots":2.0}}}}"#,
        "a".repeat(2 << 20),
        "[".repeat(DEPTH),
        "]".repeat(DEPTH),
    )
}

/// Holds permits 0 and 1 in another process, starts the root under `json`
/// and checks that nothing runs until they are released, then that at most
/// two files run at once, each once, on this process's permits.
fn first_turn_under_contention(label: &str, json: &str) {
    let gate = tempfile::tempdir().unwrap();
    let gate = gate.path().canonicalize().unwrap();
    let h = Hosted::new(Store::dev(gated(&gate)), label, 4);
    h.user_config(json);
    let holder = hp::hold_elsewhere(&h.dir, &[0, 1]);
    let root = h.repo.root.clone();
    let a = h.start(&root).unwrap();
    wait(|| a.last().is_ok_and(|o| o.ready));
    assert_eq!(h.gate.refused(&root), None);
    // Both host permits are held elsewhere: nothing starts, nothing local.
    std::thread::sleep(Duration::from_millis(1_500));
    assert_eq!(starts(&gate), 0, "no test ran without a host permit");
    assert_eq!(h.runtime.capacity().usage().local, 0);
    assert_eq!(h.gate.calls(&root), 1);

    holder.finish();
    wait(|| starts(&gate) > 0);
    std::thread::sleep(Duration::from_millis(1_000));
    let running = starts(&gate);
    assert!((1..=2).contains(&running), "{running} files at a cap of 2");
    let held = hp::busy_elsewhere(&h.dir, &[0, 1, 2, 3]);
    assert!(!held.is_empty() && held.iter().all(|i| *i < 2), "{held:?}");
    for i in &held {
        let record = read_record(&h.dir.permit(*i));
        assert_eq!(record["worktreeId"].as_str(), Some(id(&root).as_str()));
        assert_eq!(record["pid"].as_i64(), Some(i64::from(std::process::id())));
    }
    assert!(h.runtime.capacity().usage().local <= 2);

    fs::write(gate.join("go"), "").unwrap();
    all_current(&a);
    assert_eq!(starts(&gate), FILES.len(), "each file ran once");
    assert!(!retire(&a).failed);
    assert_eq!(h.finish(), Health::Ended);
}

fn all_current(a: &Handle) {
    wait(|| {
        let detail = a.status(true, end()).unwrap().detail.unwrap();
        detail.files.len() == FILES.len() && detail.files.iter().all(|f| f.current)
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn the_first_turn_runs_under_host_limits_with_permits_held_elsewhere() {
    first_turn_under_contention("first", r#"{"capacity":{"hostSlots":2}}"#);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_large_deep_two_point_zero_file_binds_the_first_turn_under_contention() {
    first_turn_under_contention("first-deep", &large_deep());
}

/// 032-602. Files side by side in one worktree, as many as the host grants:
/// its answer to the second and third request comes while the engine polls
/// the runs that are open. Then two worktrees under the same three permits.
#[test]
#[ignore = "requires paired Node executables"]
fn waiting_files_fill_the_hosts_permits_and_two_worktrees_never_exceed_them() {
    let gate = tempfile::tempdir().unwrap();
    let gate = gate.path().canonicalize().unwrap();
    let repo = gated(&gate);
    let peer = repo.linked();
    let h = Hosted::new(Store::dev(repo), "first-both", 8);
    h.user_config(r#"{"capacity":{"hostSlots":3}}"#);
    let main = h.start(&h.repo.root).unwrap();
    wait(|| starts(&gate) == 3);
    let other = h.start(&peer).unwrap();
    wait(|| other.last().is_ok_and(|o| o.ready));
    let within = || {
        assert!(h.runtime.capacity().usage().local <= 3);
        assert!(hp::busy_elsewhere(&h.dir, &[3, 4, 5, 6]).is_empty());
    };
    for _ in 0..20 {
        within();
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(starts(&gate), 3, "both worktrees together");

    fs::write(gate.join("go"), "").unwrap();
    for a in [&main, &other] {
        wait(|| {
            within();
            let detail = a.status(true, end()).unwrap().detail.unwrap();
            detail.files.len() == FILES.len() && detail.files.iter().all(|f| f.current)
        });
    }
    let ran = starts(&gate);
    assert!((FILES.len()..=2 * FILES.len()).contains(&ran), "{ran}");
    for a in [main, other] {
        assert!(!retire(&a).failed);
    }
    assert_eq!(h.finish(), Health::Ended);
}

/// Control: the same file cut by one byte is malformed, so the defaults (7
/// of 8 CPUs) apply and files start on permits 2 and up while 0 and 1 are
/// still held. The waits asserted above are the setting's doing.
#[test]
#[ignore = "requires paired Node executables"]
fn control_a_truncated_copy_runs_past_the_held_permits() {
    let gate = tempfile::tempdir().unwrap();
    let gate = gate.path().canonicalize().unwrap();
    let h = Hosted::new(Store::dev(gated(&gate)), "first-cut", 4);
    let json = large_deep();
    h.user_config(&json[..json.len() - 1]);
    let holder = hp::hold_elsewhere(&h.dir, &[0, 1]);
    let root = h.repo.root.clone();
    let a = h.start(&root).unwrap();
    wait(|| a.last().is_ok_and(|o| o.ready));
    assert_eq!(h.gate.refused(&root), None);
    wait(|| starts(&gate) > 0);
    let held = hp::busy_elsewhere(&h.dir, &[2, 3, 4, 5, 6]);
    assert!(!held.is_empty(), "files run on permits 2 and up");
    for i in &held {
        let record = read_record(&h.dir.permit(*i));
        assert_eq!(record["worktreeId"].as_str(), Some(id(&root).as_str()));
    }
    holder.finish();
    fs::write(gate.join("go"), "").unwrap();
    all_current(&a);
    assert_eq!(starts(&gate), FILES.len(), "each file ran once");
    assert!(!retire(&a).failed);
    assert_eq!(h.finish(), Health::Ended);
}

/// An unsafe file runs no work even with every permit free; a regular file
/// in its place then runs each file once under its cap.
#[test]
#[ignore = "requires paired Node executables"]
fn unsafe_settings_run_nothing_with_free_permits_then_a_replacement_runs_once() {
    for kind in Unsafe::ALL {
        let gate = tempfile::tempdir().unwrap();
        let gate = gate.path().canonicalize().unwrap();
        let h = Hosted::new(Store::dev(gated(&gate)), &format!("first-{kind:?}"), 4);
        let path = h.user_config_path();
        let what = kind.place(&path);
        let root = h.repo.root.clone();
        let bad = h.start(&root).unwrap();
        // Ends refused, never serving first: a root that served would stop the
        // wait too and fail below with the reason.
        wait(|| bad.finished() || bad.last().is_ok());
        assert!(bad.last().is_err(), "{kind:?}: served past a refusal");
        refused_by_reader(&h, &root, &path, what);
        std::thread::sleep(Duration::from_millis(1_500));
        assert_eq!(starts(&gate), 0, "{kind:?}: no test ran");
        untouched(&h, &root);
        assert!(
            hp::busy_elsewhere(&h.dir, &[0, 1, 2, 3]).is_empty(),
            "{kind:?}"
        );
        assert_eq!(h.runtime.capacity().usage().local, 0, "{kind:?}");
        assert!(retire(&bad).failed, "{kind:?}");

        fs::remove_file(&path).unwrap();
        h.user_config(&large_deep());
        let good = h.start(&root).unwrap();
        wait(|| good.last().is_ok_and(|o| o.ready));
        wait(|| starts(&gate) > 0);
        assert!(h.runtime.capacity().usage().local <= 2, "{kind:?}");
        fs::write(gate.join("go"), "").unwrap();
        all_current(&good);
        assert_eq!(starts(&gate), FILES.len(), "{kind:?}: each file ran once");
        assert_eq!(h.gate.calls(&root), 2, "{kind:?}");
        assert!(!retire(&good).failed, "{kind:?}");
        assert_eq!(h.finish(), Health::Ended, "{kind:?}");
    }
}
