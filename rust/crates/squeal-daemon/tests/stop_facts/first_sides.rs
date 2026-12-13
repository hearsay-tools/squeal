use super::*;
use StoreKind::{Code, Lint, Main};
use squeal_daemon::{
    consumers::Opened,
    lifecycle::{Owner, Registered},
    socket::Refusal,
};
use std::sync::Arc;

fn sides() -> Sides {
    Sides {
        code: Some(Complexity {
            threshold: 20,
            max_file_bytes: 524288,
        }),
        lint: true,
        not_measured: vec![],
    }
}

const COMMAND: &str = "'my 🐷'";

fn setup(w: &Writers, e: &WorktreeEnv) -> Key {
    fs::write(
        e.root().join("squeal.config.json"),
        r#"{
        "lint":{"enabled":true,"blocking":true},"complexity":{"blocking":true},
        "checks":[{"name":"early","lint":["eslint"],"at":"manual"},
                  {"name":"last","lint":true,"at":"stop"}]}
    "#,
    )
    .unwrap();
    let root = e.root().to_str().unwrap().to_owned();
    write(w, move |tx| {
        let id = ledger::register(tx, &root, &format!("{root}/.git"), true, 1)?;
        Key::new(&id, "s", "main")
    })
}

fn count(s: &Scratch, store: StoreKind, query: &str) -> i64 {
    writer::snapshot(s, store, |tx| tx.query_row(query, [], |r| r.get(0))).unwrap()
}

fn sql(w: &Writers, store: StoreKind, sql: String) {
    commit(
        &w.writer(store),
        Job::new("root", Priority::Edit, move |tx| tx.execute_batch(&sql)),
    )
}

fn producers(w: &Writers, key: &Key) {
    let id = &key.identity().worktree_id;
    sql(
        w,
        Main,
        format!(
            r#"INSERT INTO meta VALUES('revision-registered-left:{id}',
        '{{"s\nmain":{{"since":0,"gaps":[],"leftAt":2,"leftTime":40}}}}');
        INSERT INTO revisions VALUES ('{id}',1,5,NULL,0,'start','[]'),
        ('{id}',2,6,NULL,0,'watch','[]'),('{id}',3,7,NULL,0,'watch','[]');"#
        ),
    );
    sql(
        w,
        Code,
        format!(
            r#"INSERT INTO meta VALUES('pass:{id}','{{"revision":3}}');
        INSERT INTO files VALUES('{id}','x.ts','a','typescript',1,128,1,0);
        INSERT INTO counts VALUES('a','typescript',1,'[{{"qualifiedName":"f1","occurrence":0,"range":{{"startLine":2}}}}]','[]',1);"#
        ),
    );
    sql(
        w,
        Lint,
        format!(
            r#"INSERT INTO meta VALUES('lint-cursor:{id}','{{"revision":3,"environment":"env"}}');
        INSERT INTO checks VALUES(10,'stale.js','oxlint'), (11,'pending.js','oxlint');
        INSERT INTO states VALUES ('{id}',10,'fail','K','fail','F','blob',2,1,NULL,10),
            ('{id}',11,'pending',NULL,NULL,NULL,NULL,NULL,0,NULL,10);
        INSERT INTO transitions VALUES(NULL,'{id}',10,'pass-to-fail','[]','[]',2,10);"#
        ),
    );
    for n in 1..=9 {
        // 1..6 required, 7 ordinary, 8 before the start scan, 9 while away.
        let tool = if n == 7 { "eslint" } else { "oxlint" };
        let rev = match n {
            8 => 1,
            9 => 3,
            _ => 2,
        };
        sql(
            w,
            Lint,
            format!(
                r#"INSERT INTO checks VALUES({n},'file{n}.js','{tool}');
            INSERT INTO states VALUES ('{id}',{n},'fail','K','fail','F','blob',{rev},0,NULL,10);
            INSERT INTO transitions VALUES(NULL,'{id}',{n},'pass-to-fail','[{{"rule":"a","message":"bad"}}]','[]',{rev},10);"#
            ),
        );
        sql(w, Code, format!(
            "INSERT INTO checks VALUES({n},'x.ts','f{n}',0);
            INSERT INTO states VALUES('{id}',{n},'complexity','fail',23,20,10,'a',{rev},NULL,NULL);
            INSERT INTO transitions VALUES(NULL,'{id}',{n},'complexity','pass-to-fail','pass','fail',18,23,20,{rev},10);"
        ));
    }
}

fn compare(populated: bool, check: fn(&stop_facts::Facts<'_>)) {
    let (_tmp, s, _guard, w, e) = fixture();
    let key = setup(&w, &e);
    if populated {
        producers(&w, &key);
    }
    let owner = Owner::new(&s, &w, |_, _| Ok(()));
    let ext = Arc::new(external(&s, &e));
    let policy = Arc::new(Policy::read(&e, &ext, &sides()).unwrap());
    owner
        .exclusive(deadline(), || {
            let plan = owner.plan_stop_sides(&key, 50, sides(), deadline())?;
            let evidence = Arc::new(plan.decision_evidence(&s, COMMAND)?);
            let meta =
                "SELECT count(*) FROM meta WHERE key LIKE 'awaited:%' OR key LIKE 'dev-surface:%'";
            for side in [Code, Lint] {
                assert_eq!(count(&s, side, "SELECT count(*) FROM views"), 0);
                assert_eq!(count(&s, side, meta), 0);
            }
            assert_eq!(count(&s, Main, "SELECT count(*) FROM consumers"), 0);
            let (main_policy, main_ext, input) = (policy.clone(), ext.clone(), evidence.clone());
            let result = plan.register(COMMAND, move |tx, lines| {
                if populated {
                    assert!(lines.code.as_ref().unwrap().contains(COMMAND));
                    assert!(lines.lint.as_ref().unwrap().contains(COMMAND));
                }
                let captured = consumers::Facts::new(50, Harness::Codex);
                let consumer = consumers::open_at_stop(tx, &key, &captured)?.unwrap();
                let mut facts = history(tx, &consumer, &main_ext, &main_policy)?;
                facts.attach_sides(&input)?;
                check(&facts);
                let opened = Opened {
                    consumer,
                    kept: false,
                    removed: vec![],
                };
                Ok(Registered {
                    opened,
                    data: Some(facts.code_bound().cloned()),
                })
            })?;
            let awaited = "SELECT count(*) FROM meta WHERE key LIKE 'awaited:%' AND value='1'";
            assert_eq!(count(&s, Code, awaited), i64::from(!populated));
            let mut facts = writer::snapshot(&s, Main, |tx| {
                history(tx, &result.opened.consumer, &ext, &policy)
            })
            .unwrap();
            assert!(facts.code_bound() == result.data.unwrap().as_ref());
            facts.attach_sides(&evidence).unwrap();
            assert!(facts.recheck_sides(&s, 50, COMMAND).unwrap());
            facts.probe_sides(&s, 50, COMMAND);
            check(&facts);
            Ok(())
        })
        .unwrap();
    w.close().unwrap();
}

#[test]
fn first_empty_sides_predict_the_committed_probe_without_setting_awaited() {
    compare(false, |f| {
        assert!(!f.fast.newly_over && !f.fast.other_lint_failure && !f.required().blocking_lint);
        assert!(f.sides.open.is_empty() && f.sides.untold.is_empty());
    });
}

#[test]
fn resumed_seed_keeps_blocking_distinct_from_open_and_untold() {
    compare(true, |f| {
        let r = f.code_bound().unwrap();
        assert_eq!((r.since, &r.gaps), (1., &vec![(2., 3.)]));
        assert!(f.fast.newly_over && f.fast.other_lint_failure && f.required().blocking_lint);
        let code = f.sides.code_reason.as_ref().unwrap();
        assert!(
            code.contains("7 functions")
                && code.contains("f1 (x.ts:2)")
                && code.contains("and 2 more"),
            "{code}"
        );
        let required = f.sides.required_reason.as_ref().unwrap();
        assert!(
            required.contains("6 files") && required.contains("and 1 more"),
            "{required}"
        );
        let other = f.sides.other_reason.as_ref().unwrap();
        assert!(other.contains("file7.js"));
        for reason in [code, required, other] {
            assert!(reason.contains(COMMAND));
        }
        assert_eq!(f.required().open_lint, ["last", "last"]);
        assert_eq!(f.sides.open[0].path, "pending.js");
        assert_eq!(f.sides.open[1].path, "stale.js");
        assert!(f.required().untold_lint.is_empty() && f.sides.untold.is_empty());
    });
}

#[path = "first_guards.rs"]
mod guards;
