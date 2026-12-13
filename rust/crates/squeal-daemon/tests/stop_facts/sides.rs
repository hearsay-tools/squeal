use super::*;
use squeal_daemon::surfaces::{self, Complexity, Target};
#[test]
fn actual_sides_sixth_failure_waiting_lint_new_crossing_and_recheck() {
    let (_tmp, s, _guard, w, e) = fixture();
    fs::write(
        e.root().join("squeal.config.json"),
        r#"{
        "lint":{"enabled":true,"blocking":true},"complexity":{"blocking":true},
        "checks":[{"name":"early","lint":["eslint"],"at":"manual"},
                  {"name":"last","lint":true,"at":"stop"}]}
    "#,
    )
    .unwrap();
    let pin = register(&w, &e);
    let ext = external(&s, &e);
    let code = Complexity {
        threshold: 20,
        max_file_bytes: 524288,
    };
    let policy = Policy::read(
        &e,
        &ext,
        &Sides {
            code: Some(code),
            lint: true,
            not_measured: vec![],
        },
    )
    .unwrap();
    assert_eq!(policy.lint_group("eslint"), None);
    assert_eq!(policy.lint_group("oxlint"), Some("last"));
    let target = Target {
        consumer: pin.key().identity().clone(),
        generation: pin.generation().clone(),
    };
    let lint = w.writer(StoreKind::Lint);
    let c = w.writer(StoreKind::Code);
    commit(&lint, surfaces::seed_lint(target.clone(), 1, "sq".into()));
    let id = ext.worktree().to_owned();
    commit(
        &c,
        Job::new("root", Priority::Edit, move |tx| {
            tx.execute_batch(&format!(r#"INSERT INTO meta VALUES('pass:{id}','{{"revision":1}}');
 INSERT INTO checks VALUES(1,'x.ts','fn',0);
 INSERT INTO files VALUES('{id}','x.ts','a','typescript',1,128,1,0);
 INSERT INTO counts VALUES('a','typescript',1,'[{{"qualifiedName":"fn","occurrence":0,"range":{{"startLine":2}},"complexity":23}}]','[]',1);
 INSERT INTO states VALUES('{id}',1,'complexity','pass',18,20,10,'a',1,NULL,NULL);"#))
        }),
    );
    commit(
        &c,
        surfaces::seed_code(target, 1, code, "sq".into(), vec![]),
    );
    let id = ext.worktree().to_owned();
    commit(
        &lint,
        Job::new("root", Priority::Edit, move |tx| {
            for n in 1..=6 {
                let tool = if n == 6 { "oxlint" } else { "eslint" };
                tx.execute_batch(&format!(r#"INSERT INTO checks VALUES({n},'file{n}.js','{tool}');
 INSERT INTO states VALUES('{id}',{n},'fail','K','fail','F','blob',2,0,NULL,100);
 INSERT INTO transitions VALUES(NULL,'{id}',{n},'pass-to-fail','[{{"rule":"a","message":"bad"}}]','[]',2,100);"#))?;
            }
            tx.execute_batch(&format!("INSERT INTO checks VALUES(7,'z','oxlint'),(8,'b','oxlint'),(9,'c','oxlint');
 INSERT INTO states VALUES ('{id}',7,'pending',NULL,NULL,NULL,NULL,NULL,0,NULL,100),('{id}',8,'unknown',NULL,NULL,NULL,NULL,NULL,1,NULL,100),('{id}',9,'unknown',NULL,NULL,NULL,NULL,NULL,0,NULL,100);"))
        }),
    );
    let mut facts =
        writer::snapshot(&s, StoreKind::Main, |tx| history(tx, &pin, &ext, &policy)).unwrap();
    facts.probe_sides(&s, 50, "sq");
    assert!(facts.recheck_sides(&s, 50, "sq").unwrap());
    let req = facts.required();
    assert_eq!(req.open_lint, ["last", "last"]);
    assert_eq!(req.untold_lint, ["last"]);
    assert!(req.blocking_lint && facts.fast.other_lint_failure && !facts.fast.newly_over);
    assert_eq!(facts.sides.open[0].path, "b");
    assert_eq!(facts.sides.untold[0].path, "file6.js");
    let id = ext.worktree().to_owned();
    commit(
        &c,
        Job::new("root", Priority::Edit, move |tx| {
            tx.execute_batch(&format!("UPDATE states SET outcome='fail',value=23,edited_revision=2,edited_at=100;
 INSERT INTO transitions VALUES(NULL,'{id}',1,'complexity','pass-to-fail','pass','fail',18,23,20,2,100);"))
        }),
    );
    assert!(!facts.recheck_sides(&s, 50, "sq").unwrap());
    facts.probe_sides(&s, 50, "sq");
    assert!(facts.fast.newly_over);
    commit(
        &lint,
        Job::new("root", Priority::Edit, |tx| {
            tx.execute_batch("DELETE FROM states WHERE check_id=7")
        }),
    );
    assert!(!facts.recheck_sides(&s, 50, "sq").unwrap());
    facts.probe_sides(&s, 50, "sq");
    // Change the old mark without changing the displayed files.
    let changed = commit(
        &lint,
        Job::new("root", Priority::Edit, |tx| {
            tx.execute(
                "UPDATE meta SET value=json_set(value,'$.failures',1) WHERE key LIKE 'lint-told:%'",
                [],
            )
        }),
    );
    assert_eq!(changed, 1);
    assert!(!facts.recheck_sides(&s, 50, "sq").unwrap());
    commit(
        &lint,
        Job::new("root", Priority::Edit, |tx| {
            tx.execute("DELETE FROM meta WHERE key LIKE 'lint-told:%'", [])
        }),
    );
    facts.probe_sides(&s, 50, "sq");
    assert!(facts.sides.lint_error.is_some() && facts.fast.newly_over);
    assert!(facts.recheck_sides(&s, 50, "sq").is_err());
    w.close().unwrap();
}

#[path = "first_sides.rs"]
mod first;
