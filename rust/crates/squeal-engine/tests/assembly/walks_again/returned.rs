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

#[derive(Clone, Copy, Debug)]
enum Stop {
    Listed,
    Ran,
    Whole,
}

/// Give workers only to first parts. As soon as the whole listing is
/// published we can check the queue, before any more results arrive.
fn advance(e: &mut WorktreeEngine, stop: Stop) {
    until(|| {
        let allow = e.partial_inventory();
        e.step_with(
            0,
            1000,
            |a| allow.then(|| squeal_scheduler::Grant::local(a.want)),
            |_| {},
        )
        .unwrap();
        if let Some((token, write)) = e.pending() {
            let here = e.partial_inventory()
                && matches!(
                    (stop, write),
                    (Stop::Listed, Write::Inventory(_)) | (Stop::Ran, Write::Results(_))
                );
            e.ack(token).unwrap();
            if here {
                return true;
            }
        }
        e.control().ready
    });
}

/// Every test reads two inputs. The first edit picks a reader. Its undo
/// comes with a namesake edit, which can displace it in a one-file tier.
/// Draw the two members and how far the first publication gets each time.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn generated_edits_leave_every_miss_scheduled_at_its_key() {
    for (count, seed) in [(3, 1098_u32), (4, 1084), (5, 1095), (6, 1098)] {
        let mut x = seed;
        let mut draw = |n: usize| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as usize % n
        };
        let t = Scratch::new(&format!("draw-{count}"));
        remove(&t, "a.test.mjs");
        t.write("squeal.config.json", r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"runner":{"tierSize":1}}"#);
        for n in 0..count {
            t.write(&format!("reader{n}.mjs"), "");
            t.write(&format!("t{n:02}.mjs"), "");
            t.write(&test(n), &format!("import test from 'node:test';import './reader{n}.mjs';import './t{n:02}.mjs';test('x',()=>{{}});"));
        }
        let walks = count % 2 == 1;
        let mut reg = t.reg();
        reg.whole_listing = 1;
        reg.long_listing = if walks { usize::MAX } else { 1 };
        let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
        advance(&mut e, Stop::Whole);
        for round in 0..3 {
            let a = draw(count);
            let b = (a + 1 + draw(count - 1)) % count;
            let stop = [Stop::Listed, Stop::Ran, Stop::Whole][draw(3)];
            if walks {
                t.write(&format!("new{round}.md"), "");
            }
            let path = format!("reader{a}.mjs");
            t.write(&path, "// changed");
            e.reconcile();
            advance(&mut e, stop);
            assert_eq!(e.partial_inventory(), !matches!(stop, Stop::Whole));
            t.write(&path, "");
            edit(&t, &mut e, &format!("t{b:02}.mjs"));
            advance(&mut e, Stop::Whole);
            let work = e.handover();
            let files = e.status().files;
            assert_eq!(files.len(), count);
            for f in files.into_iter().filter(|f| !f.current) {
                let queued = work
                    .queued
                    .iter()
                    .any(|(file, key)| file == &f.file && key == &f.key);
                let running = work
                    .claimed
                    .iter()
                    .any(|c| c.file == f.file && c.key == f.key);
                assert!(
                    queued || running,
                    "{count} files, seed {seed}, round {round}, {a} then {b} at {stop:?}: {f:?}, {work:?}"
                );
            }
        }
        e.shutdown().unwrap();
    }
}
