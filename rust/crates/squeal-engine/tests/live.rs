//! 032-55: native edits only. No injected hints or explicit reconciliation.
#[path = "live/driver.rs"]
mod driver;
#[path = "live/fixture.rs"]
mod fixture;

use driver::{Pair, current, file, settled};
use squeal_engine::{
    assembly::Status,
    outcomes::{Decision, Kind, Known, Outcome},
};
use std::{fs, time::Instant};

const DEP: &str = "dependent.test.mjs";
const OTHER: &str = "other.test.mjs";
const ADDED: &str = "added.test.mjs";

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE and the committed runner host"]
fn linked_worktrees_follow_edits() {
    let scratch = fixture::Scratch::new();
    let mut pair = Pair {
        a: scratch.start("main", "SQUEAL_NODE"),
        b: scratch.start("linked", "SQUEAL_PEER_NODE"),
        start: Instant::now(),
    };
    assert_ne!(pair.a.engine.worktree(), pair.b.engine.worktree());
    let (a, b) = pair.until("baseline", |a, b| settled(a, 0, 2) && settled(b, 0, 2));
    pair.a.baseline(&a);
    pair.b.baseline(&b);
    assert_ne!(pair.a.version, pair.b.version);
    let baseline = current(&a, DEP, Outcome::Pass);
    let peer = current(&b, DEP, Outcome::Pass);
    assert_eq!(baseline.run.commit, peer.run.commit);
    assert_ne!(baseline.key, peer.key);
    let unrelated = current(&a, OTHER, Outcome::Pass);

    let helper = pair.a.root.join("helper.mjs");
    fs::write(&helper, "export default 'broken';").unwrap();
    let failed = pair.changed(1, &[Kind::PassToFail]);
    let first = current(&failed, DEP, Outcome::Fail);
    assert_ne!(first.key, baseline.key);
    assert_eq!(current(&failed, OTHER, Outcome::Pass), unrelated);

    // Different bytes force a real second run, not a lookup at the failing key.
    fs::write(&helper, "export default 'broken'; // again").unwrap();
    let repeated = pair.changed(2, &[]);
    let second = current(&repeated, DEP, Outcome::Fail);
    assert_ne!(second.key, first.key);
    assert_ne!(second.run.run_id, first.run.run_id);
    let fingerprint = |k: &Known| k.states.iter().find_map(|s| s.fingerprint.clone()).unwrap();
    assert_eq!(fingerprint(second), fingerprint(first));

    let tmp = pair.a.root.join("helper.mjs.tmp.123.abc");
    fs::write(&tmp, "export default 'ok';").unwrap();
    fs::rename(tmp, &helper).unwrap();
    let recovered = pair.changed(3, &[Kind::FailToPass]);
    let restored = current(&recovered, DEP, Outcome::Pass);
    assert_eq!(restored.key, baseline.key);
    assert_eq!(current(&recovered, OTHER, Outcome::Pass), unrelated);

    let latest = pair.reject_stale_pass(restored);
    assert_eq!(current(&latest, OTHER, Outcome::Pass), unrelated);
    assert_eq!(current(&pair.b.engine.status(), DEP, Outcome::Pass), peer);
    assert!(pair.b.results.is_empty());
    pair.relist_peer(&latest, peer);
    pair.a.shutdown();
    pair.b.shutdown();
}

impl Pair {
    fn changed(&mut self, revision: i64, transitions: &[Kind]) -> Status {
        let (a, _) = self.until("helper edit", |a, b| {
            settled(a, revision, 2) && settled(b, 0, 2)
        });
        assert!(self.b.results.is_empty());
        self.a.accepted(&a, DEP, transitions);
        a
    }

    fn reject_stale_pass(&mut self, restored: &Known) -> Status {
        let helper = self.a.root.join("helper.mjs");
        let entered = self.a.temp.join("entered");
        fs::write(&helper, "export default 'gate';").unwrap();
        let (blocked, _) = self.until("test holding old bytes", |a, _| {
            a.executing && entered.exists()
        });
        assert_eq!(blocked.revision, 4);
        assert!(blocked.ready && blocked.running && !file(&blocked, DEP).current);
        let old_key = &file(&blocked, DEP).key;
        assert_ne!(Some(old_key), restored.key.as_ref());

        // Prevent ordinary preemption, not observation. Require a *completed*
        // passing run at the old key, not just successful cancellation.
        self.a.engine.hold_until(Some(u64::MAX));
        fs::write(helper, "export default 'broken'; // during run").unwrap();
        let (moved, _) = self.until("watch while executing", |a, _| a.revision == 5);
        assert!(moved.executing && !file(&moved, DEP).current);
        fs::write(self.a.temp.join("release"), "").unwrap();
        let (stale, _) = self.until("stale completion", |a, _| {
            assert!(!file(a, DEP).current, "stale pass published: {a:?}");
            !a.running && a.ready
        });
        assert_eq!(
            fs::read_to_string(self.a.temp.join("passed")).unwrap(),
            "gate"
        );
        assert!(!self.b.temp.join("entered").exists());
        assert_eq!(self.a.results.len(), 1);
        let batch = self.a.results.pop().unwrap();
        assert_eq!((batch.run.revision, batch.revision), (4, 5));
        assert_eq!(batch.files.len(), 1);
        let rejected = &batch.files[0];
        assert_eq!(rejected.file.path, DEP);
        assert_eq!(&rejected.key, old_key);
        assert_eq!(rejected.decision, Decision::Stale);
        assert!(rejected.transitions.is_empty() && rejected.states.is_empty());
        assert_eq!(file(&stale, DEP).known.as_ref(), Some(restored));
        assert_ne!(&file(&stale, DEP).key, old_key);
        self.a.engine.hold_until(None);
        let latest = self.changed(5, &[Kind::PassToFail]);
        assert_eq!(
            current(&latest, DEP, Outcome::Fail).key.as_ref(),
            Some(&file(&stale, DEP).key)
        );
        latest
    }

    fn relist_peer(&mut self, latest: &Status, peer: &Known) {
        let added = self.b.root.join(ADDED);
        fs::write(
            &added,
            "import test from 'node:test'; test('added', () => {});",
        )
        .unwrap();
        let (_, b) = self.until("added test", |a, b| settled(a, 5, 2) && settled(b, 1, 3));
        self.b.accepted(&b, ADDED, &[]);
        current(&b, ADDED, Outcome::Pass);
        fs::remove_file(added).unwrap();
        let (_, b) = self.until("removed test", |a, b| settled(a, 5, 2) && settled(b, 2, 2));
        assert!(!b.files.iter().any(|f| f.file.path == ADDED));
        // A watch revision with no impacted tests must not start a tier.
        fs::write(self.b.root.join("unrelated.txt"), "not an input").unwrap();
        let (a, b) = self.until("unrelated edit", |a, b| {
            settled(a, 5, 2) && settled(b, 3, 2)
        });
        assert_eq!(current(&b, DEP, Outcome::Pass), peer);
        assert_eq!(
            current(&a, DEP, Outcome::Fail),
            current(latest, DEP, Outcome::Fail)
        );
        assert!(self.a.results.is_empty() && self.b.results.is_empty());
    }
}
