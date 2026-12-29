use super::{NOTE, PROOFS, count, history, killed, many, on_writer, proofs};

// The progress note moves at the end of each job. Change the rows there so
// the next transaction sees a different selection or remote under the same id.
#[test]
fn each_job_uses_its_own_remote_and_selection_bytes() {
    let (repo, _) = many(24);
    let db = repo.fault_db();
    on_writer(&repo, r#"
        INSERT INTO meta VALUES ('failed-run-remotes','{"ts":{"p\u0000f009.js":"old","p\u0000f017.js":"old"}}');
        CREATE TEMP TRIGGER advance AFTER UPDATE ON main.meta WHEN NEW.key LIKE 'dev.ledger.%.copying'
        BEGIN
          UPDATE meta SET value=CASE NEW.value WHEN '8' THEN replace(value,'old','new')
            WHEN '16' THEN 'bad json' ELSE value END WHERE key='failed-run-remotes';
          UPDATE runs SET test_files=CASE NEW.value WHEN '8' THEN replace(test_files,'f010.js','other.js')
            WHEN '16' THEN replace(test_files,'other.js','f010.js')
            WHEN '24' THEN replace(test_files,'f017.js','f018.js') ELSE test_files END;
        END;
    "#.into());
    repo.start("changed").retire().unwrap();
    let rows = proofs(&db);
    assert_eq!(rows.len(), 23);
    assert!(rows[8].0.ends_with(r#""f009.js"]"#));
    assert!(rows[8].1.contains(r#""remote":"new""#));
    assert!(rows[9].0.ends_with(r#""f011.js"]"#));
    assert!(rows[15].0.ends_with(r#""f017.js"]"#));
    assert!(rows[15].1.contains(r#""remote":null"#));
    assert_eq!(count(&db, NOTE), 0);
}

#[test]
fn unchanged_selection_bytes_do_not_prove_run_metadata() {
    for change in [
        "started_at=99",
        "ended_at=1",
        "worktree_id='peer'",
        "revision=7",
        "end_state=NULL",
        "test_files='bad'",
    ] {
        let (repo, _) = many(8);
        let db = repo.fault_db();
        on_writer(
            &repo,
            format!(
                "CREATE TEMP TRIGGER advance AFTER UPDATE ON main.meta
            WHEN NEW.key LIKE 'dev.ledger.%.copying' BEGIN UPDATE runs SET {change}; END;"
            ),
        );
        repo.start("changed").retire().unwrap();
        assert_eq!(count(&db, PROOFS), 8, "{change}");
        assert_eq!(count(&db, NOTE), 0);
    }
}

#[test]
fn a_resume_uses_the_new_remote_even_over_the_reuse_limits() {
    let (repo, wt) = many(16);
    let mut db = repo.fault_db();
    db.execute_batch(
        r#"
        INSERT INTO meta VALUES ('failed-run-remotes','{"ts":{"p\u0000x.js":"old"}}');
        UPDATE runs SET test_files=test_files || printf('%300000s','');
    "#,
    )
    .unwrap();
    killed(&repo, "f009.js", "killed");
    let first = proofs(&db);
    assert_eq!(first.len(), 8);
    db.execute_batch(
        "UPDATE meta SET value=replace(value,'old','new') || printf('%2200000s','')
        WHERE key='failed-run-remotes';",
    )
    .unwrap();
    repo.start("resume").retire().unwrap();
    assert!(proofs(&db).starts_with(&first));
    let known = history(&mut db, &wt);
    assert_eq!(known.len(), 17);
    assert_eq!(known.last().unwrap().1.remote.as_deref(), Some("new"));
}
