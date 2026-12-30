
/// Independent review: a worktree used again after its hosts slept still has
/// no request to run a lookup-only miss. A passive status is ordinary use.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn independent_quiet_peer_miss_stays_unrun_on_passive_use() {
    let t = Scratch::new("independent-quiet-peer");
    let mut e = lookup(&t, "");
    assert!(e.quiet().unwrap());
    grow(&mut e, ".tmp/input");
    assert!(e.control().quiet);
    assert!(e.look_after_rest());
    ready(&mut e, 0);
    let f = &e.status().files[0];
    assert!(f.known.is_none());
    assert_eq!(f.phase, None, "no edit and no request after peer growth");
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(700) {
        assert!(pump(&mut e, 0).is_none());
        std::thread::sleep(Duration::from_millis(5));
    }
    e.shutdown().unwrap();
}
