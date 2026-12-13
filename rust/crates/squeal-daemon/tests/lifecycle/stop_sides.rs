use super::*;

#[test]
fn preflight_does_not_set_awaited_or_pay_views() {
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let _guard = owner::acquire(&scratch);
    let writers = Writers::open(&scratch).unwrap();
    let owner = Owner::new(&scratch, &writers, forget);
    let key = key(&root, "s", "main");
    let mut policy = sides();
    policy.not_measured.clear();
    owner
        .exclusive(deadline(), || {
            let plan = owner.plan_stop_sides(&key, 77, policy, deadline())?;
            let lines = plan.render("sq")?;
            assert_eq!(
                lines.code.as_deref(),
                Some("Complexity: counting has not started.")
            );
            assert_eq!(
                lines.lint.as_deref(),
                Some("Lint: linting has not started.")
            );
            Ok(())
        })
        .unwrap();
    for side in [StoreKind::Code, StoreKind::Lint] {
        writer::snapshot(&scratch, side, |tx| {
            let n: i64 = tx.query_row("SELECT count(*) FROM meta WHERE key LIKE 'awaited:%' OR key LIKE 'dev-surface:%' OR key LIKE 'seeded:%' OR key LIKE 'lint-told:%'", [], |r| r.get(0))?;
            assert_eq!(n, 0);
            Ok(())
        }).unwrap();
    }
    writers.close().unwrap();
}

use StoreKind::{Code, Lint, Main};
use lifecycle::Registered;
use squeal_daemon::surfaces::{self, Boundary, Read, Target};

fn with_owner(run: impl FnOnce(&Owner, &Writers, &Scratch, Key)) {
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let _guard = owner::acquire(&scratch);
    let writers = Writers::open(&scratch).unwrap();
    let owner = Owner::new(&scratch, &writers, forget);
    owner
        .exclusive(deadline(), || {
            run(&owner, &writers, &scratch, key(&root, "s", "main"));
            Ok(())
        })
        .unwrap();
    writers.close().unwrap();
}

fn policy() -> Sides {
    Sides {
        not_measured: vec![],
        ..sides()
    }
}

fn register(tx: &Transaction<'_>, k: &Key) -> Sql<Registered<()>> {
    let consumer = consumers::open_at_stop(tx, k, &Facts::new(77, Harness::Codex))?
        .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
    Ok(Registered {
        opened: Opened {
            consumer,
            kept: false,
            removed: vec![],
        },
        data: Some(()),
    })
}

fn scalar(scratch: &Scratch, kind: StoreKind, query: &str) -> i64 {
    writer::snapshot(scratch, kind, |tx| {
        tx.query_row(query, [], |row| row.get(0))
    })
    .unwrap()
}

fn counted(writers: &Writers, key: &Key) {
    let wt = key.identity().worktree_id.clone();
    write(writers, Code, move |tx| {
        tx.execute(
            "INSERT INTO meta VALUES (?,?)",
            (format!("pass:{wt}"), r#"{"revision":1}"#),
        )?;
        Ok(())
    });
}

#[test]
fn a_side_line_can_tip_the_header_over_budget_before_any_store_is_paid() {
    with_owner(|owner, writers, scratch, k| {
        counted(writers, &k);
        let wt = k.identity().worktree_id.clone();
        write(writers, Main, move |tx| {
            tx.execute_batch(
                "INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
                VALUES(1,'test','app','x','red',0,1)",
            )?;
            tx.execute(
                "INSERT INTO known_states(worktree_id,check_id,outcome,validity,fingerprint)
                VALUES(?,1,'fail','current','F')",
                [&wt],
            )?;
            Ok(())
        });
        for head in [9_978, 9_947] {
            let plan = owner.plan_stop_sides(&k, 77, policy(), deadline()).unwrap();
            let key = k.clone();
            let result = plan.register("sq", move |tx, lines| {
                let result = register(tx, &key)?;
                let code = lines.code.as_deref().unwrap();
                assert_eq!(code, "Complexity: 0 functions over 20; sq code lists them.");
                assert_eq!(
                    lines.lint.as_deref(),
                    Some("Lint: linting has not started.")
                );
                let size = 1 + code.encode_utf16().count();
                assert_eq!(size, 53);
                if head + size > 10_000 {
                    return Err(rusqlite::Error::InvalidQuery);
                }
                Ok(result)
            });
            if head == 9_978 {
                assert!(matches!(result, Err(Refusal::Failed)));
                assert_eq!(scalar(scratch, Main, "SELECT count(*) FROM consumers"), 0);
                assert_eq!(
                    scalar(scratch, Main, "SELECT count(*) FROM consumer_views"),
                    0
                );
                assert_eq!(
                    scalar(
                        scratch,
                        Main,
                        "SELECT count(*) FROM meta WHERE key LIKE 'dev.%'"
                    ),
                    0
                );
                for side in [Code, Lint] {
                    assert_eq!(
                        scalar(
                            scratch,
                            side,
                            "SELECT count(*) FROM meta WHERE key NOT LIKE 'pass:%'"
                        ),
                        0
                    );
                }
            } else {
                let pin = result.unwrap().opened.consumer;
                assert_eq!(
                    scalar(
                        scratch,
                        Main,
                        "SELECT count(*) FROM consumer_views WHERE fingerprint='F'"
                    ),
                    1
                );
                let lines =
                    writer::snapshot(scratch, Main, |tx| lifecycle::lines(tx, &pin, "sq")).unwrap();
                assert_eq!(
                    lines.code.as_deref(),
                    Some("Complexity: 0 functions over 20; sq code lists them.")
                );
                assert!(matches!(
                    owner.plan_stop_sides(&k, 77, policy(), deadline()),
                    Err(Refusal::Conflict)
                ));
            }
        }
    });
}

#[test]
fn apply_only_observed_failures_even_when_the_producer_moves_before_main() {
    with_owner(|owner, writers, scratch, k| {
        counted(writers, &k);
        let wt = k.identity().worktree_id.clone();
        write(writers, Lint, move |tx| {
            tx.execute(
                "INSERT INTO meta VALUES (?,?)",
                (
                    format!("lint-cursor:{wt}"),
                    r#"{"revision":1,"environment":"env"}"#,
                ),
            )?;
            tx.execute_batch("INSERT INTO checks VALUES(1,'x.js','eslint')")?;
            tx.execute(
                "INSERT INTO states VALUES (?,1,'fail','K','fail','F','blob',1,0,NULL,10)",
                [&wt],
            )?;
            tx.execute(
                "INSERT INTO transitions VALUES(NULL,?,1,'pass-to-fail','[]','[]',1,10)",
                [&wt],
            )?;
            Ok(())
        });
        let plan = owner.plan_stop_sides(&k, 77, policy(), deadline()).unwrap();
        let wt = k.identity().worktree_id.clone();
        write(writers, Lint, move |tx| {
            tx.execute_batch("UPDATE states SET judged_fingerprint='G',judged_revision=2;")?;
            tx.execute(
                "INSERT INTO transitions VALUES(NULL,?,1,'fail-changed','[{\"rule\":\"no-alert\",\"message\":\"new\"}]','[]',2,80)",
                [&wt],
            )?;
            Ok(())
        });
        let wt = k.identity().worktree_id.clone();
        write(writers, Code, move |tx| {
            tx.execute_batch("INSERT INTO checks VALUES(1,'a.js','f',0)")?;
            tx.execute(
                "INSERT INTO states VALUES(?,1,'complexity','fail',23,20,80,'a',80,NULL,NULL)",
                [&wt],
            )?;
            tx.execute("INSERT INTO transitions VALUES(NULL,?,1,'complexity','pass-to-fail','pass','fail',18,23,20,2,80)",[&wt])?;
            Ok(())
        });
        let result = plan
            .register("'x 🐷'", move |tx, lines| {
                assert_eq!(
                    lines.code.as_deref(),
                    Some("Complexity: 0 functions over 20; 'x 🐷' code lists them.")
                );
                assert_eq!(
                    lines.lint.as_deref(),
                    Some("Lint: 1 file with findings; 'x 🐷' lint lists them.")
                );
                register(tx, &k)
            })
            .unwrap();
        let pin = result.opened.consumer;
        assert_eq!(
            scalar(
                scratch,
                Lint,
                "SELECT count(*) FROM views WHERE fingerprint='F' AND told='count'"
            ),
            1
        );
        assert_eq!(scalar(scratch, Code, "SELECT count(*) FROM views"), 0);
        let target = Target {
            consumer: pin.key().identity().clone(),
            generation: pin.generation().clone(),
        };
        let read = Read {
            target: &target,
            at: 90,
            since: None,
            command: "sq",
            boundary: Boundary::Tool,
            blocking: false,
        };
        let lint = surfaces::prepare_lint(scratch, read).unwrap();
        assert_eq!(lint.untold.len(), 1);
        let code =
            surfaces::prepare_code(scratch, read, policy().code.unwrap(), Default::default())
                .unwrap();
        assert_eq!(code.changes, 1);
    });
}
