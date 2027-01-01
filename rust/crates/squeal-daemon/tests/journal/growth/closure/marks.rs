//! The stable release marks each module that a run loaded (`observedModules`),
//! also where only the walk of one worktree names it. Such a mark is no input
//! there nor here. Vitest gives the marks, so these tests write them.
use super::*;

/// The keys at which the store has a result of the test.
fn proven_at(repo: &Repo) -> BTreeSet<String> {
    repo.read(|tx| {
        let sql = "SELECT DISTINCT r.key FROM results r JOIN checks c ON c.id=r.check_id
            WHERE c.test_path=?";
        let mut rows = tx.prepare(sql)?;
        rows.query_map([X], |r| r.get(0))?.collect()
    })
}

/// As a store in which only a walk of another worktree named these files.
fn only_marked(repo: &Repo, marks: &str) {
    let sql = "INSERT INTO meta VALUES (?,?)
        ON CONFLICT(key) DO UPDATE SET value=excluded.value";
    let db = repo.fault_db();
    for (family, names) in [("observed", "[]"), ("observedModules", marks)] {
        let row = (format!("{family}.app"), format!(r#"{{"{X}":{names}}}"#));
        db.execute(sql, row).unwrap();
    }
}

/// The record has the mark of `a2` alone, and here only a run tells that the
/// test loads it. The first run does, and no pass is saved without it.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_run_learns_a_name_that_has_only_a_mark_before_it_saves_a_pass() {
    let repo = chain();
    let mut own = tree(&repo, &repo.root, "own");
    assert!(touch(&mut own, "a1.mjs", &module(&[(2, Run)], 1)));
    assert_eq!(recorded(&repo), names(&["a2.mjs"]));
    let (full, results) = (own.keys(), proven_at(&repo));
    assert!(results.contains(&full[X]));
    own.j.retire().unwrap();
    only_marked(&repo, r#"["a2.mjs"]"#);

    let mut j = repo.start("again");
    ready(&mut j);
    let mut own = Tree { j, ..own };
    let without = own.keys()[X].clone();
    assert_ne!(without, full[X], "the mark is an input");
    let current = |tree: &Tree<'_>| {
        let files = tree.j.engine().status().files;
        files.iter().find(|f| f.file.path == X).unwrap().current
    };
    assert!(!current(&own));
    own.j.engine_mut().hold_until(None);
    own.current();
    own.proven();
    // A run found the name, so its own result was for nothing (no row in
    // `runs`), and the one from before counts at the whole key.
    assert_eq!(own.keys(), full);
    assert_eq!(recorded(&repo), names(&["a2.mjs"]));
    assert_eq!(proven_at(&repo), results, "a pass without the name");
    assert!(touch(&mut own, "a2.mjs", &module(&[], 1)));
    own.j.retire().unwrap();
}

/// The other worktree imports `a5`. Its mark is no news for this one, which
/// learns the file from its own run and from nothing else.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_mark_hides_no_read_of_a_worktree_that_runs_later() {
    let repo = chain();
    let own = tree(&repo, &repo.root, "own");
    let keys = own.keys();
    own.j.retire().unwrap();
    only_marked(&repo, r#"["a0.mjs","a1.mjs","a2.mjs","a5.mjs"]"#);
    let ran = runs(&repo);
    let mut own = tree(&repo, &repo.root, "marked");
    assert_eq!((own.keys(), runs(&repo)), (keys, ran));
    assert!(!touch(&mut own, "a5.mjs", &module(&[], 1)));
    let before = proven_at(&repo);
    assert!(touch(&mut own, "a0.mjs", &module(&[(5, Run)], 1)));
    assert_eq!(recorded(&repo), names(&["a5.mjs"]));
    let new: Vec<_> = (proven_at(&repo).difference(&before).cloned()).collect();
    assert_eq!(new, [own.keys()[X].clone()], "a pass without the name");
    // A restart has the same key from the store.
    let keys = own.keys();
    own.j.retire().unwrap();
    let mut own = tree(&repo, &repo.root, "own again");
    assert_eq!(own.keys(), keys);
    assert!(touch(&mut own, "a5.mjs", &module(&[], 2)));
    own.j.retire().unwrap();
}
