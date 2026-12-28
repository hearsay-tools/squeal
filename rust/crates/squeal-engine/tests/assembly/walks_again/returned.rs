//! 032-1076. Two first parts before the next whole listing. The second
//! leaves out a test that ran in the first, and its key comes back.
use super::*;

fn returned(name: &str, long: usize, new_file: bool) {
    let (t, mut e, mut log) = listed_as(name, (3, long), |t| {
        t.write("shared.mjs", "export default 1;");
        t.write("wide.mjs", "export default 1;");
        t.write("via.mjs", "import './wide.mjs';");
        for (n, load) in [
            (1, "import './wide.mjs';"),
            (2, "import './wide.mjs';"),
            (4, "import './via.mjs';import './shared.mjs';"),
        ] {
            t.write(
                &test(n),
                &format!("import test from 'node:test';{load}test('x',()=>{{}});"),
            );
        }
    });
    let row = |e: &WorktreeEngine| {
        e.status()
            .files
            .into_iter()
            .find(|f| f.file.path == test(4))
    };
    // K1: the two direct readers go first. Give the rest no workers.
    t.write("wide.mjs", "export default 2;");
    e.reconcile();
    until(|| {
        if e.partial_inventory() {
            log.step(&mut e);
        } else {
            e.step_with(0, 1000, |_| None, |_| {}).unwrap();
            if let Some((token, _)) = e.pending() {
                e.ack(token).unwrap();
            }
        }
        !e.partial_inventory()
            && e.control().ready
            && row(&e).is_some_and(|f| f.phase == Some(Phase::Queued))
    });
    let k1 = row(&e).unwrap().key;
    assert!(!log.ran().contains(test(4).as_str()));

    // K2: the edit's own test runs before the rest is listed.
    if new_file {
        t.write("notes.md", "every walk is doubtful");
    }
    t.write("shared.mjs", "export default 2;");
    e.reconcile();
    log.until(&mut e, |log, _| log.ran().contains(test(4).as_str()));
    assert!(e.partial_inventory());
    assert_ne!(row(&e).unwrap().key, k1);

    // K1 again, beside two edits whose own tests fill the tier.
    t.write("shared.mjs", "export default 1;");
    edit(&t, &mut e, "t05.mjs");
    edit(&t, &mut e, "t06.mjs");
    log.rest(&mut e);
    assert_eq!(log.first_parts().last().unwrap(), &[test(5), test(6)]);
    assert_eq!(row(&e).unwrap().key, k1);
    for f in e.status().files {
        assert!(f.current, "{name}: {f:?}, runs {:?}", log.runs);
    }
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_queued_key_returns_after_a_long_listing_started() {
    returned("returned-long", 12, false);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_queued_key_returns_while_every_walk_is_made_again() {
    returned("returned-walks", usize::MAX, true);
}
