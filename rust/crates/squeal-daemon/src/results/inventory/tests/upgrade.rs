//! 032-1108. Use the real writer, including the digest for an old-key lookup.
use super::*;
use crate::results::{apply, dormant, load, stored};

const RUST: &str = "0123456789abcdef0123456789abcdef-1";
const STABLE: &str = "01234567-89ab-4cde-8567-89abcdef0123";

fn save(tx: &Transaction<'_>, run: &str, remote: bool) {
    let mut batch = late("idle.js").with_run(run);
    let c = &mut batch.changes[0];
    c.remote = remote.then(|| "fake".into());
    batch.selection = to_string(&Value::Array(vec![stored::recorded(
        &c.file,
        [(K, c.states.as_slice())].into_iter(),
    )]));
    apply(tx, &batch).unwrap();
}

fn hit(tx: &Transaction<'_>, wt: &str) -> bool {
    !dormant::lookup(tx, wt, &[(TestFileRef::new("app", "idle.js"), K.into())])
        .unwrap()
        .is_empty()
}

#[test]
fn a_remote_pass_and_its_inherited_copy_are_owed_even_after_a_kill() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    for wt in [ROOT, PEER] {
        tx.execute("INSERT INTO test_file_keys VALUES (?,'app','idle.js',?,3,NULL)", [wt,K]).unwrap();
    }
    save(&tx, RUST, true);
    let found = dormant::lookup(&tx, PEER, &[(TestFileRef::new("app", "idle.js"), K.into())]).unwrap();
    assert_eq!(found.len(), 1);
    dormant::adopt(&tx, PEER, &found, 4, 100).unwrap();
    tx.commit().unwrap();
    let tx = db.transaction().unwrap();
    upgrade(&tx, false).unwrap();
    tx.rollback().unwrap(); // Lost before commit.
    let tx = db.transaction().unwrap();
    assert!(hit(&tx, "new"));
    upgrade(&tx, false).unwrap();
    tx.commit().unwrap();
    let tx = db.transaction().unwrap();
    assert!(!hit(&tx, "new"), "an old pass reached a new worktree");
    for wt in [ROOT, PEER] {
        let known = load(&tx, wt).unwrap();
        assert_eq!(known.len(), 1);
        assert_ne!(known[0].1.key.as_deref(), Some(K));
        assert_eq!(keys(&tx, wt), [row("idle.js", None, 3, Some("queued"))]);
        assert!(states(&tx, wt).iter().all(|s| s.1 == "pending"));
    }
}

fn upgrade(_: &Transaction<'_>, _: bool) -> Result<()> { Ok(()) }
