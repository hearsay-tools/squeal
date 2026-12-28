
/// Review 1076b. A test waits for its run at key K1. The first part of an edit runs it at K2. The
/// next edit takes that back, so the key is K1 again, and its first part has room for others only.
fn taken_back(name: &str, listed: fn(&str, fn(&Scratch)) -> (Scratch, WorktreeEngine, Log)) {
    let (t, mut e, mut log) = listed(name, |t| {
        t.write("shared.mjs", "export default 1;");
        t.write("wide.mjs", "export default 1;");
        t.write("via.mjs", "import './wide.mjs';");
        for (n, load) in [(1, "import './wide.mjs';"), (2, "import './wide.mjs';"), (4, "import './via.mjs';import './shared.mjs';")] {
            t.write(&test(n), &format!("import test from 'node:test';{load}test('x',()=>{{}});"));
        }
    });
    let busy = |e: &mut WorktreeEngine| {
        e.step_with(0, 1000, |_| None, |_| {}).unwrap();
        if let Some((token, _)) = e.pending() {
            e.ack(token).unwrap();
        }
    };
    let row = |e: &WorktreeEngine| {
        let files = e.status().files;
        files.into_iter().find(|f| f.file.path == test(4))
    };
    // K1: it waits for its turn.
    t.write("wide.mjs", "export default 2;");
    e.reconcile();
    until(|| {
        if e.partial_inventory() { log.step(&mut e) } else { busy(&mut e) }
        !e.partial_inventory() && e.control().ready && row(&e).is_some_and(|f| f.phase == Some(Phase::Queued))
    });
    let k1 = row(&e).unwrap().key;
    assert!(!log.ran().contains(test(4).as_str()));
    // K2: its run is saved.
    t.write("shared.mjs", "export default 2;");
    e.reconcile();
    log.until(&mut e, |log, _| log.ran().contains(test(4).as_str()));
    // K1 again, beside two edits whose own tests fill the tier.
    t.write("shared.mjs", "export default 1;");
    edit(&t, &mut e, "t05.mjs");
    edit(&t, &mut e, "t06.mjs");
    log.rest(&mut e);
    let now = row(&e).unwrap();
    println!("{name}: lists {:?}\nruns {:?}\nphase {:?} current {} known {:?}", log.lists.iter().map(|l| (l.0, l.1.len())).collect::<Vec<_>>(), log.runs, now.phase, now.current, now.known.is_some());
    assert_eq!(now.key, k1);
    let open: Vec<_> = e.status().files.into_iter().filter(|f| !f.current).map(|f| f.file.path).collect();
    assert_eq!(open, Vec::<String>::new(), "{name}: no result, and nothing of it is queued or runs");
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn lost_head_rule() {
    taken_back("lost-rule", |n, b| listed_as(n, (3, 12), b));
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn lost_head_no_rule() {
    taken_back("lost-no-rule", |n, b| listed_as(n, (3, usize::MAX), b));
}
