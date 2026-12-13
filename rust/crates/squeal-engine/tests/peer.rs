//! A second worktree learns a dynamic import after this worktree settled.
#[path = "peer/fixture.rs"]
mod fixture;
use fixture::*;
use squeal_engine::assembly::Seed;

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn peer_growth_rekeys_like_restart() {
    let t = Scratch::new(true);
    let mut w = t.start("w", "first", Seed::default());
    let local = settle(&mut w);
    assert!(!w.merge_shared(Some(&local), &[]).unwrap());
    let old = w.status().files.remove(0);
    assert!(old.current);
    let mut p = t.start("p", "peer", Seed::default());
    let peer = settle(&mut p);
    p.shutdown().unwrap();
    w.hold_until(Some(u64::MAX));
    assert!(w.merge_shared(Some(&peer), &[]).unwrap());
    assert!(!w.control().ready);
    assert!(!w.status().files[0].current);
    assert!(w.request(std::slice::from_ref(&old.file), 100).is_err());
    w.reconcile();
    until(|| {
        assert!(!w.merge_shared(Some(&peer), &[]).unwrap());
        ready(&mut w)
    });
    let hot = w.status().files.remove(0);
    assert_ne!(hot.key, old.key);
    assert!(!hot.current);
    assert_eq!(hot.known.as_ref().unwrap().key.as_ref(), Some(&old.key));
    assert!(!w.merge_shared(Some(&local), &[]).unwrap());
    assert!(w.control().ready);
    w.shutdown().unwrap();

    let mut seed = Seed {
        observed: Some(union(local, peer)),
        ..Seed::default()
    };
    seed.known.push((old.file, old.known.unwrap()));
    let mut restarted = t.start("w", "restart", seed);
    restarted.hold_until(Some(u64::MAX));
    until(|| ready(&mut restarted));
    let fresh = restarted.status().files.remove(0);
    assert_eq!(hot.key, fresh.key);
    assert!(!fresh.current);
    restarted.shutdown().unwrap();
}
