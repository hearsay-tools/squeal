use super::*;

#[test]
fn no_candidate_skips_only_the_delete_not_the_witness_withdrawal() {
    use rusqlite::hooks::{AuthAction, AuthContext, Authorization};

    let mut db = database();
    let tx = db.transaction().unwrap();
    tx.execute(
        "INSERT INTO test_file_keys VALUES ('root','app','idle.js',?,3,NULL)",
        [K],
    )
    .unwrap();
    save(&tx, RUST, true);
    // Only stable rows remain, but the Rust witness still needs withdrawal.
    tx.execute("UPDATE results SET run_id=?", [STABLE]).unwrap();
    tx.commit().unwrap();
    db.authorizer(Some(|c: AuthContext<'_>| match c.action {
        AuthAction::Delete {
            table_name: "results",
        } => Authorization::Deny,
        _ => Authorization::Allow,
    }))
    .unwrap();
    let tx = db.transaction().unwrap();
    upgrade(&tx, true).unwrap();
    assert_eq!(keys(&tx, ROOT), [row("idle.js", None, 3, Some("queued"))]);
    assert!(states(&tx, ROOT).iter().all(|s| s.1 == "pending"));
}

#[test]
fn a_late_orphan_result_is_deleted_but_lookalikes_stay() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    tx.execute(
        "INSERT INTO checks VALUES(1,'file','app','a.js','',NULL,NULL,NULL,0,1)",
        [],
    )
    .unwrap();
    for (key, run) in [
        ("stable", STABLE),
        ("empty", "0123456789abcdef0123456789abcdef-"),
        ("bad", "0123456789abcdef0123456789abcdef-1x"),
        ("late", "ffffffffffffffffffffffffffffffff-123"),
    ] {
        tx.execute(
            "INSERT INTO results(check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,recorded_at,last_used_at)
             VALUES (1,?,'pass',1,'root',3,0,?,100,100)",
            [key, run],
        )
        .unwrap();
    }
    upgrade(&tx, true).unwrap();
    let kept: String = tx
        .query_row(
            "SELECT group_concat(key ORDER BY key) FROM results",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(kept, "bad,empty,stable");
}
