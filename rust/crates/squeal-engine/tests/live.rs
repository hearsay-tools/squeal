//! 032-55: native edits only. No injected hints or explicit reconciliation.
#[path = "live/driver.rs"]
mod driver;
#[path = "live/fixture.rs"]
mod fixture;

use driver::{Pair, current, settled};
use squeal_engine::outcomes::{Kind, Outcome};
use std::{fs, time::Instant};

const DEP: &str = "dependent.test.mjs";
const OTHER: &str = "other.test.mjs";

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE and the committed runner host"]
fn linked_worktrees_follow_edits() {
    let scratch = fixture::Clone::new();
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
    fs::write(pair.a.root.join("helper.mjs"), "export default 'broken';").unwrap();
    let (a, b) = pair.until("failure", |a, b| settled(a, 1, 2) && settled(b, 0, 2));
    pair.a.accepted(&a, DEP, &[Kind::PassToFail]);
    let failed = current(&a, DEP, Outcome::Fail);
    assert_ne!(failed.key, baseline.key);
    assert_eq!(current(&a, OTHER, Outcome::Pass), unrelated);
    assert_eq!(current(&b, DEP, Outcome::Pass), peer);
    assert!(pair.b.results.is_empty());
    pair.a.engine.shutdown().unwrap();
    pair.b.engine.shutdown().unwrap();
}
