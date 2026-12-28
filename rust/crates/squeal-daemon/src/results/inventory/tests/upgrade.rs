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
        tx.execute(
            "INSERT INTO test_file_keys VALUES (?,'app','idle.js',?,3,NULL)",
            [wt, K],
        )
        .unwrap();
    }
    save(&tx, RUST, true);
    let found =
        dormant::lookup(&tx, PEER, &[(TestFileRef::new("app", "idle.js"), K.into())]).unwrap();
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

use crate::results::upgrade::apply as upgrade;

#[test]
fn only_the_first_open_decides_and_a_second_upgrade_keeps_the_replacement() {
    for witness in ["local", "failed", "machine", "configured", "stable"] {
        let mut db = database();
        let tx = db.transaction().unwrap();
        tx.execute(
            "INSERT INTO test_file_keys VALUES ('root','app','idle.js',?,3,NULL)",
            [K],
        )
        .unwrap();
        save(&tx, RUST, false);
        if witness == "machine" {
            tx.execute(
                "INSERT INTO meta VALUES('remote-machine:hash:box','{}')",
                [],
            )
            .unwrap();
        }
        if matches!(witness, "failed" | "stable") {
            let id = if witness == "stable" { STABLE } else { RUST };
            tx.execute("INSERT INTO meta VALUES ('failed-run-remotes',json_object(?,json_object('file','fake')))",[id]).unwrap();
        }
        upgrade(&tx, witness == "configured").unwrap();
        let keep = matches!(witness, "local" | "stable");
        assert_eq!(hit(&tx, "new"), keep, "{witness}");
        assert_eq!(keys(&tx, ROOT)[0].1.is_some(), keep, "{witness}");
        tx.commit().unwrap();
        let tx = db.transaction().unwrap();
        if !keep {
            tx.execute("UPDATE test_file_keys SET key=?,pending=NULL", [K])
                .unwrap();
            save(&tx, "0123456789abcdef0123456789abcdef-2", true);
        }
        upgrade(&tx, true).unwrap();
        assert!(hit(&tx, "new"), "{witness}");
    }
}

#[test]
fn a_stable_run_stays_even_in_a_configured_clone() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    tx.execute(
        "INSERT INTO test_file_keys VALUES ('root','app','idle.js',?,3,NULL)",
        [K],
    )
    .unwrap();
    save(&tx, STABLE, true);
    upgrade(&tx, true).unwrap();
    assert_eq!(load(&tx, ROOT).unwrap()[0].1.key.as_deref(), Some(K));
    assert!(hit(&tx, "new"));
}
