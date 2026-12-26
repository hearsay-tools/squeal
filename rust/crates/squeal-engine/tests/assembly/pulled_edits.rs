//! 032-1000. Files changed while no daemon ran, as a pull does it. The next
//! start finds them, and an edit made right after it is listed with them. What
//! they reach directly is not the edit's own.
use super::edit_first::{begun, edit, passed, test, tiers};
use super::first_part::{restart_over, set, stopped};
use super::*;

/// Tests 0 and 1 load a source that the pull changes. Tests 3 to 8 do that too
/// and reach `shared.mjs` through another module. Test 12 loads `shared.mjs`,
/// and test 11 `other.mjs`. No source but `t*.mjs` has the name of a test.
fn pulled(name: &str, sources: usize) -> (Scratch, Seed) {
    let (t, mut seed) = stopped(name, 0);
    let body = |loads: &[String]| {
        let loads = loads.iter().map(|name| format!("import './{name}.mjs';"));
        let loads: String = loads.collect();
        format!("import test from 'node:test';{loads}test('x',()=>{{}});")
    };
    for name in ["shared", "other"] {
        t.write(&format!("{name}.mjs"), "export default 1;");
    }
    for n in 0..sources {
        t.write(&format!("old{n}.mjs"), "export default 1;");
    }
    for n in [0, 1, 3, 4, 5, 6, 7, 8] {
        let olds = (0..sources).filter(|old| old % 9 == n || n > 1);
        let mut loads: Vec<_> = olds.map(|old| format!("old{old}")).collect();
        if n > 1 {
            loads.push(format!("t{n:02}"));
            t.write(&format!("t{n:02}.mjs"), "import './shared.mjs';");
        }
        t.write(&test(n), &body(&loads));
    }
    t.write(&test(11), &body(&["other".into()]));
    t.write(&test(12), &body(&["shared".into()]));
    passed(&t, &mut seed);
    for n in 0..sources {
        t.write(&format!("old{n}.mjs"), "export default 2;");
    }
    (t, seed)
}

/// Below ten sources the stable counts them as edits too, from ten on as
/// catch-up. No test of theirs is left out for the edit.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edits_direct_tests_run_before_those_of_what_was_pulled() {
    for sources in [2, 12] {
        for edits in [&["shared.mjs"][..], &["shared.mjs", "other.mjs"]] {
            let (t, seed) = pulled(&format!("pulled{sources}-{}", edits.len()), sources);
            let mut e = restart_over(&t, seed, 99);
            begun(&mut e);
            edits.iter().for_each(|name| edit(&t, &mut e, name));
            let tiers = tiers(&mut e);
            let own = if edits.len() == 1 {
                set([12])
            } else {
                set([11, 12])
            };
            let first = tiers[0].1.iter().cloned().collect();
            assert!(own.is_subset(&first), "{sources} {edits:?}: {tiers:?}");
            let ran: std::collections::BTreeSet<_> =
                tiers.iter().flat_map(|t| t.1.iter().cloned()).collect();
            let all = &set([0, 1, 3, 4, 5, 6, 7, 8]) | &own;
            assert_eq!(ran, all, "{sources} {edits:?}");
            e.shutdown().unwrap();
        }
    }
}

/// Without an edit nothing changes for them.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn what_was_pulled_runs_without_an_edit() {
    for (sources, kind) in [
        (2, squeal_scheduler::Kind::Edit),
        (12, squeal_scheduler::Kind::Backlog),
    ] {
        let (t, seed) = pulled(&format!("pulled{sources}"), sources);
        let mut e = restart_over(&t, seed, 99);
        let tiers = tiers(&mut e);
        assert_eq!(tiers[0].0, kind, "{tiers:?}");
        let ran = tiers.iter().flat_map(|t| t.1.iter().cloned());
        let ran: std::collections::BTreeSet<_> = ran.collect();
        assert_eq!(ran, set([0, 1, 3, 4, 5, 6, 7, 8]), "{sources}");
        e.shutdown().unwrap();
    }
}
