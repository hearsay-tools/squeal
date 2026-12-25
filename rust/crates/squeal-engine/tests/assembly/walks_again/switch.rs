//! A checkout that also adds a file makes every walk doubtful, but it is no
//! edit (032-734). Its tests wait for their turn, and the listing is made once.
use super::super::edit_first::tiers;
use super::*;
use squeal_scheduler::Kind;

type Tiers = Vec<(Kind, Vec<String>)>;

/// Two tests read the twelve sources that move, and no test has their names.
fn switched(name: &str, edited: Option<&str>) -> (Vec<Vec<String>>, Tiers) {
    let start = || {
        listed_with(name, |t| {
            let reads: String = (0..12).map(|n| format!("import './lib{n}.mjs';")).collect();
            for n in 0..12 {
                t.write(&format!("lib{n}.mjs"), "export default 1;");
            }
            for n in [4, 7] {
                let text = format!("import test from 'node:test';{reads}test('x',()=>{{}});");
                t.write(&test(n), &text);
            }
        })
    };
    let change = |t: &Scratch, e: &mut WorktreeEngine| {
        for n in 0..12 {
            t.write(&format!("lib{n}.mjs"), "export default 2;");
        }
        t.write("added.mjs", "export default 1;");
        let before = e.ledger().number();
        e.reconcile();
        until(|| {
            pump(e, 0);
            e.ledger().number() == before + 1
        });
        if let Some(name) = edited {
            edit(t, e, name);
        }
    };
    let (t, mut e, mut log) = start();
    change(&t, &mut e);
    log.rest(&mut e);
    let parts = log.first_parts().iter().map(|p| p.to_vec()).collect();
    assert_as_fresh(&t, e);
    drop(t);
    let (t, mut e, _) = start();
    change(&t, &mut e);
    let tiers = tiers(&mut e);
    e.shutdown().unwrap();
    (parts, tiers)
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_checkout_that_adds_a_file_is_no_first_part() {
    let (parts, tiers) = switched("switch", None);
    assert!(parts.is_empty(), "{parts:?}");
    assert!(tiers.iter().all(|t| t.0 == Kind::Backlog), "{tiers:?}");
    assert_eq!(tiers.iter().flat_map(|t| &t.1).count(), 2, "{tiers:?}");
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_after_a_checkout_still_runs_first() {
    let (parts, tiers) = switched("switch-edit", Some("t05.mjs"));
    assert_eq!(parts, [[test(5)]]);
    assert_eq!(tiers[0], (Kind::Edit, vec![test(5)]));
    assert!(tiers[1..].iter().all(|t| t.0 == Kind::Backlog), "{tiers:?}");
    assert_eq!(tiers.iter().flat_map(|t| &t.1).count(), 3, "{tiers:?}");
}
