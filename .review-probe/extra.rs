
/// Independent review: sleeping, then an ordinary hook/use, must not request
/// a lookup-only miss. Record actual test-body execution, not just queue state.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn independent_quiet_peer_miss_stays_unrun_on_passive_use() {
    let t = Scratch::new("independent-quiet-peer");
    let mut e = lookup(&t, "fs.writeFileSync('../autoran','started');");
    assert!(!t.0.join("autoran").exists());
    assert!(e.quiet().unwrap());
    grow(&mut e, ".tmp/input");
    assert!(e.control().quiet);
    assert!(e.look_after_rest());
    ready(&mut e, 0);
    let phase = e.status().files[0].phase.clone();
    let start = Instant::now();
    let mut results = 0;
    while start.elapsed() < Duration::from_secs(3) {
        results += usize::from(pump(&mut e, 0).is_some());
        std::thread::sleep(Duration::from_millis(5));
    }
    let ran = t.0.join("autoran").exists();
    let current = e.status().files[0].current;
    e.shutdown().unwrap();
    eprintln!("QUIET_PEER phase={phase:?} results={results} test_body_ran={ran} current={current}");
    assert!(!ran && results == 0, "no edit and no request after peer growth");
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn independent_sleeping_old_pass_remains_demand_for_status_wait_and_retry() {
    for ask in 0..3 {
        let t = Scratch::new("independent-old-pass");
        let mut e = lookup(&t, "fs.writeFileSync('../autoran','started');");
        let file=e.status().files[0].file.clone();
        e.request(std::slice::from_ref(&file),60_000).unwrap();
        scratch::saves(&mut e);
        fs::remove_file(t.0.join("autoran")).unwrap();
        assert!(e.quiet().unwrap());
        grow(&mut e,".tmp/input");
        assert!(!e.status().files[0].current);
        assert!(e.look_after_rest());
        ready(&mut e,0);
        assert!(!e.status().files[0].current);
        match ask {
            0 => (), // Plain status: the existing lost pass already owes work.
            1 => e.request(std::slice::from_ref(&file),60_000).unwrap(),
            _ => e.request_backlog(std::slice::from_ref(&file)).unwrap(),
        }
        scratch::saves(&mut e);
        let ran=t.0.join("autoran").exists();
        e.shutdown().unwrap();
        eprintln!("SLEEPING_OLD_PASS ask={ask} test_body_ran={ran}");
        assert!(ran);
    }
}
