//! 032-1076. All walks are kept, but every test of a long list gets a new key
//! and a new row. The edit's own tests do not wait for that.
use super::*;

/// The whole lists that were published.
fn whole(log: &Log) -> usize {
    log.lists.iter().filter(|l| !l.0).count()
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_beside_a_long_list_runs_its_own_test_before_the_rest_is_keyed() {
    // One test is the edit's own, and 13 are left out.
    for (long, first) in [(12, true), (13, false)] {
        let (t, mut e, mut log) = listed_as(&format!("long-{long}"), (3, long), |_| ());
        edit(&t, &mut e, "t05.mjs");
        log.until(&mut e, |log, _| !log.runs.is_empty());
        assert_eq!(whole(&log), usize::from(!first), "{:?}", log.lists);
        assert_eq!(e.partial_inventory(), first);
        log.rest(&mut e);
        assert_eq!(log.runs, [[test(5)]]);
        assert_eq!(whole(&log), 1, "{:?}", log.lists);
        assert_as_fresh(&t, e);
    }
}

/// Twelve of the fourteen load the file, and a tier has room for all of them.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_of_nearly_every_test_is_listed_once() {
    let before = |t: &Scratch| {
        let settings = fs::read_to_string(t.0.join("repo/squeal.config.json")).unwrap();
        let settings = settings.replace("\"tierSize\":2", "\"tierSize\":20");
        t.write("squeal.config.json", &settings);
        for n in 0..12 {
            let text = "import test from 'node:test';import './shared.mjs';test('x',()=>{});";
            t.write(&test(n), text);
        }
        t.write("shared.mjs", "export default 1;");
    };
    for (file, first, ran) in [("shared.mjs", false, 12), ("t12.mjs", true, 1)] {
        let (t, mut e, mut log) = listed_as(&format!("nearly-{ran}"), (13, 5), before);
        edit(&t, &mut e, file);
        log.rest(&mut e);
        assert_eq!(!log.first_parts().is_empty(), first, "{file}");
        assert_eq!((log.ran().len(), whole(&log)), (ran, 1), "{file}");
        assert_as_fresh(&t, e);
    }
}

/// Each step comes when the engine has seen the one before, while the edit's own
/// test runs in its first part, or while the rest is listed. The same tests end
/// with the same keys as in an engine that lists everything at once.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn what_moves_beside_the_first_part_is_judged_as_without_one() {
    type Move = (&'static str, &'static [fn(&Scratch)], &'static [usize]);
    let moves: [Move; 5] = [
        (
            "another",
            &[|t| t.write("t06.mjs", "export default 3;")],
            &[6],
        ),
        ("again", &[|t| t.write("t05.mjs", "export default 4;")], &[]),
        ("back", &[|t| t.write("t05.mjs", "export default 1;")], &[]),
        (
            "gone",
            &[|t| t.write("extra.mjs", ""), |t| remove(t, "extra.mjs")],
            &[],
        ),
        (
            "switch",
            &[|t| {
                for n in 0..4 {
                    t.write(&format!("t{n:02}.mjs"), "export default 3;");
                }
                remove(t, "old.mjs");
            }],
            &[0, 1, 2, 3],
        ),
    ];
    for (name, steps, more) in moves {
        for listing in [false, true] {
            let name = format!("beside-{name}-{listing}");
            // The start runs this test too, and nothing holds it then.
            let (t, mut e, mut log) = listed_as(&name, (3, 3), |t| {
                blocked(t, 5);
                release(t);
            });
            let flag = |name: &str| t.0.join("tmp").join(name);
            fs::remove_file(flag("done")).unwrap();
            _ = fs::remove_file(flag("started"));
            t.write("t05.mjs", "export default 2;");
            e.reconcile();
            log.until(&mut e, |_, _| flag("started").exists());
            assert!(e.partial_inventory(), "{name}");
            if listing {
                release(&t);
                log.until(&mut e, |log, _| !log.runs.is_empty());
            }
            for step in steps {
                let before = e.status().revision;
                step(&t);
                e.reconcile();
                log.until(&mut e, |_, e| e.status().revision > before);
            }
            release(&t);
            log.rest(&mut e);
            let mut ran = log.ran();
            ran.remove(test(5).as_str());
            let due: std::collections::BTreeSet<_> = more.iter().map(|&n| test(n)).collect();
            assert_eq!(ran, names(&due), "{name}: {:?}", log.runs);
            for f in e.status().files {
                let due = due.contains(&f.file.path) || f.file.path == test(5);
                assert!(!due || f.current, "{name}: {f:?}");
            }
            assert_as_fresh(&t, e);
        }
    }
}
