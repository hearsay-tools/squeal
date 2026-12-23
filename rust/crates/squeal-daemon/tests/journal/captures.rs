//! 032-554. A capture makes only what no earlier capture of its engine made.
use super::fixture::*;
use squeal_daemon::journal::Journal;
use squeal_engine::assembly::Write;
use std::fs;

const TEST: &str = "import './repo.mjs'; import test from 'node:test'; test('works',()=>{});";

fn publish(j: &mut Journal) -> (usize, usize) {
    let before = j.made();
    drive(j, |j| {
        matches!(j.engine().pending(), Some((_, Write::Inventory(_))))
    });
    commit(j);
    (j.made().0 - before.0, j.made().1 - before.1)
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_capture_names_and_packs_only_what_is_new() {
    let repo = Repo::live(TEST, true);
    fs::write(repo.root.join("later.mjs"), "export default 1;").unwrap();
    let mut a = repo.start("a");
    a.engine_mut().hold_until(Some(u64::MAX));
    let list = || {
        repo.read(|tx| {
            tx.query_row("SELECT closure_paths FROM test_files", [], |r| {
                r.get::<_, String>(0)
            })
        })
    };
    let (names, graphs) = publish(&mut a);
    assert!(names > 1 && graphs == 2, "{names} names, {graphs} graphs");
    let first = list();
    assert!(first.contains(r#""repo.mjs""#) && !first.contains("later.mjs"));

    a.engine_mut().reconcile();
    assert_eq!(publish(&mut a), (0, 0));
    fs::write(repo.root.join("repo.mjs"), "export default 2;").unwrap();
    a.engine_mut().reconcile();
    assert_eq!(publish(&mut a), (0, 0), "new content, the same names");
    assert_eq!(list(), first);

    let text = "import './later.mjs'; export default 2;";
    fs::write(repo.root.join("repo.mjs"), text).unwrap();
    a.engine_mut().reconcile();
    assert_eq!(publish(&mut a).0, 1);
    let second = list();
    assert!(second.contains(r#""repo.mjs""#) && second.contains(r#""later.mjs""#));
    // Another engine without a memory publishes the same text.
    a.retire().unwrap();
    let mut b = repo.start("b");
    b.engine_mut().hold_until(Some(u64::MAX));
    publish(&mut b);
    assert_eq!(list(), second);
    b.retire().unwrap();
}
