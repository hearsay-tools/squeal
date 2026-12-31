#[test]
#[ignore]
fn review_recover() {
    let mut h = Hunt::new(71803);
    let root = h.root(0);
    let config = root.join("vitest.config.mjs");
    let original = fs::read(&config).unwrap();
    for edit in [false, true] {
        fs::write(&config, "throw new Error('incomplete config');\n").unwrap();
        let t = &mut h.trees[0];
        t.journal().engine_mut().reconcile();
        let start = Instant::now();
        while t.engine().control().problem.is_none() {
            assert!(start.elapsed().as_secs()<16, "no pause reached"); t.turn();
        }
        eprintln!("REPAIR edit={edit} problem={:?}", t.engine().control().problem);
        t.journal().engine_mut().set_asked(true);
        for _ in 0..3 {
            t.journal().engine_mut().reconcile(); t.turn();
            assert!(!t.engine().control().ready);
        }
        if edit { world::put(&root,"src/m2.mjs","export default 3;\n"); }
        fs::write(&config, &original).unwrap();
        for _ in 0..12 { t.turn(); }
        t.journal().engine_mut().set_asked(false);
        let done=Instant::now();
        while done.elapsed().as_secs()<15 {
            t.turn(); let c=t.engine().control();
            if c.ready && !c.running && t.engine().status().files.iter().all(|f| f.current) {break}
        }
        let c=t.engine().control();
        eprintln!("RECOVER edit={edit} elapsed={:?} ready={} running={} problem={:?}", done.elapsed(), c.ready, c.running, c.problem);
        assert!(c.ready && !c.running);
        h.log.push(format!("recover {edit}"));
        h.check(0,"recovered",true);
        assert_eq!(world::plain(&root),world::truth(&root));
    }
    h.trees.into_iter().for_each(Life::end);
}
#[test]
#[ignore]
fn review_peer_missed() {
    let mut h = Hunt::new(71804);
    let root=h.root(0); let peer=h.root(1);
    let b=&mut h.trees[1];
    let start=Instant::now();
    while !b.journal().engine_mut().quiet().unwrap() {assert!(start.elapsed().as_secs()<8); b.turn()}
    assert!(b.engine().control().quiet);
    world::put(&root,".build/d57.txt","3");
    world::put(&root,"src/pick.txt","57");
    h.log.push("a grows".into());
    h.trees[0].look(); assert!(h.settle(0));
    let b=&mut h.trees[1];
    let changed=b.journal().refresh_shared().unwrap();
    let c=b.engine().control();
    eprintln!("PEER updated={changed} quiet={} missed={} ready={}",c.quiet,c.missed,c.ready);
    h.check(1,"before peer wake",false);
    // While opening the quiet peer, edit its actual input. Nobody asks again.
    world::put(&peer,".build/d0.txt","5");
    let b=&mut h.trees[1];
    let woke=b.journal().engine_mut().look_after_rest();
    let done=Instant::now();
    while done.elapsed().as_secs()<15 {
        b.turn(); let c=b.engine().control();
        if c.revision>0 && c.ready && !c.quiet && !c.running && b.engine().status().files.iter().all(|f| f.current) {break}
    }
    let c=b.engine().control();
    eprintln!("AWAKE woke={woke} time={:?} ready={} quiet={} missed={} rev={} running={}", done.elapsed(),c.ready,c.quiet,c.missed,c.revision,c.running);
    h.log.push("b edited".into());
    h.check(1,"peer result",true);
    assert_eq!(world::plain(&peer),world::truth(&peer));
    assert!(h.settle(0));
    eprintln!("PAIR {:?}", h.counts);
    h.trees.into_iter().for_each(Life::end);
}
