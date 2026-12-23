use super::*;

fn mark(writers: &Writers, kind: StoreKind, name: String, value: &str) {
    let raw = value.to_owned();
    write(writers, kind, move |tx| {
        tx.execute("INSERT OR REPLACE INTO meta VALUES (?,?)", (&name, &raw))?;
        Ok(())
    });
}

const STAMPS: &str = "SELECT count(*) FROM meta WHERE key LIKE 'dev-surface:%'";
const LINES: &str = "SELECT count(*) FROM meta WHERE key LIKE 'dev.lifecycle-lines:%'";
const AWAITED: &str = "SELECT count(*) FROM meta WHERE key LIKE 'awaited:%' AND value='1'";

#[test]
fn reject_an_unusable_side_but_never_read_a_disabled_one() {
    with_owner(|owner, writers, scratch, k| {
        let wt = &k.identity().worktree_id;
        mark(
            writers,
            Lint,
            format!("dev-surface:{wt}:s:main"),
            r#"["s","main",null,1]"#,
        );
        assert!(matches!(
            owner.plan_stop_sides(&k, 77, policy(), deadline()),
            Err(Refusal::Failed)
        ));
        assert_eq!(scalar(scratch, Main, "SELECT count(*) FROM consumers"), 0);
        assert_eq!(scalar(scratch, Code, AWAITED), 0);
        let disabled = Sides {
            code: None,
            not_measured: vec![],
            lint: false,
        };
        let plan = owner.plan_stop_sides(&k, 77, disabled, deadline()).unwrap();
        let result = plan
            .register("sq", move |tx, lines| {
                assert!(lines.code.is_none() && lines.lint.is_none());
                register(tx, &k)
            })
            .unwrap();
        let saved = writer::snapshot(scratch, Main, |tx| {
            lifecycle::lines(tx, &result.opened.consumer, "sq")
        })
        .unwrap();
        assert!(saved.code.is_none() && saved.lint.is_none());
        assert_eq!(scalar(scratch, Code, STAMPS), 0);
        assert_eq!(
            scalar(
                scratch,
                Lint,
                r#"SELECT count(*) FROM meta WHERE value='["s","main",null,1]'"#
            ),
            1
        );
    });
}

#[test]
fn identity_and_absence_must_still_match_in_main() {
    with_owner(|owner, writers, scratch, k| {
        let child = Key::new(&k.identity().worktree_id, "s", "sub").unwrap();
        assert!(matches!(
            owner.plan_stop_sides(&child, 77, policy(), deadline()),
            Err(Refusal::Invalid)
        ));
        assert!(matches!(
            owner.plan_stop_sides(&k, 77, policy(), Instant::now()),
            Err(Refusal::Unavailable)
        ));
        let wrong = owner.plan_stop_sides(&k, 77, policy(), deadline()).unwrap();
        let other = Key::new("linked", "s", "main").unwrap();
        assert!(
            wrong
                .register("sq", move |tx, _| register(tx, &other))
                .is_err()
        );
        assert_eq!(scalar(scratch, Main, "SELECT count(*) FROM consumers"), 0);
        let plan = owner.plan_stop_sides(&k, 77, policy(), deadline()).unwrap();
        let raced = k.clone();
        write(writers, Main, move |tx| {
            register(tx, &raced)?;
            Ok(())
        });
        let called = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = called.clone();
        assert!(
            plan.register("sq", move |tx, _| {
                flag.store(true, std::sync::atomic::Ordering::Release);
                register(tx, &k)
            })
            .is_err()
        );
        assert!(!called.load(std::sync::atomic::Ordering::Acquire));
        assert_eq!(scalar(scratch, Main, LINES), 0);
        assert_eq!(scalar(scratch, Code, STAMPS), 0);
        assert_eq!(scalar(scratch, Lint, STAMPS), 0);
    });
}

#[test]
fn old_stamp_mark_and_pass_views_are_all_preconditions_not_just_failing_views() {
    for what in ["stamp", "mark", "view", "awaited", "pass"] {
        with_owner(|owner, writers, scratch, k| {
            let wt = k.identity().worktree_id.clone();
            let plan = owner.plan_stop_sides(&k, 77, policy(), deadline()).unwrap();
            match what {
                "stamp" => mark(
                    writers,
                    Code,
                    format!("dev-surface:{wt}:s:main"),
                    r#"["s","main","g11111111111111111111111111111111",1]"#,
                ),
                "mark" => mark(writers, Code, format!("seeded:{wt}:s:main"), "77"),
                "view" => write(writers, Code, move |tx| {
                    tx.execute("INSERT INTO views VALUES (?,'s','main',1,'complexity','pass',20,'full',77)", [&wt])?;
                    Ok(())
                }),
                "awaited" => mark(writers, Code, format!("awaited:{wt}"), "other"),
                _ => counted(writers, &k),
            }
            let res = plan.register("sq", move |tx, _| register(tx, &k));
            assert!(matches!(res, Err(Refusal::Conflict)), "{what}");
            assert_eq!(scalar(scratch, Main, "SELECT count(*) FROM consumers"), 1);
            assert_eq!(scalar(scratch, Main, LINES), 0);
            assert_eq!(scalar(scratch, Code, AWAITED), 0);
            assert_eq!(
                scalar(scratch, Code, "SELECT count(*) FROM views"),
                i64::from(what == "view")
            );
            assert_eq!(scalar(scratch, Lint, STAMPS), 0);
        });
    }
}

#[test]
fn lint_conflict_does_not_replace_the_newer_mark_or_publish_complete_lines() {
    with_owner(|owner, writers, scratch, k| {
        let plan = owner.plan_stop_sides(&k, 77, policy(), deadline()).unwrap();
        mark(
            writers,
            Lint,
            format!("lint-told:{}:s:main", k.identity().worktree_id),
            "newer",
        );
        assert!(matches!(
            plan.register("sq", move |tx, _| register(tx, &k)),
            Err(Refusal::Conflict)
        ));
        assert_eq!(scalar(scratch, Code, AWAITED), 1);
        assert_eq!(scalar(scratch, Code, STAMPS), 1);
        assert_eq!(scalar(scratch, Lint, STAMPS), 0);
        assert_eq!(
            scalar(
                scratch,
                Lint,
                "SELECT count(*) FROM meta WHERE value='newer'"
            ),
            1
        );
        assert_eq!(scalar(scratch, Main, LINES), 0);
    });
}

#[test]
fn identical_session_on_another_root_cannot_change_the_header_or_receive_its_seed() {
    with_owner(|owner, writers, scratch, k| {
        let wt = &k.identity().worktree_id;
        mark(writers, Lint, format!("lint-off:{wt}"), "off {cmd} 🐷");
        let plan = owner.plan_stop_sides(&k, 77, policy(), deadline()).unwrap();
        counted(writers, &Key::new("other", "s", "main").unwrap());
        mark(writers, Lint, "lint-told:other:s:main".into(), "unaltered");
        let reg = plan
            .register("'x'", move |tx, lines| {
                assert_eq!(
                    lines.code.as_deref(),
                    Some("Complexity: counting has not started.")
                );
                assert_eq!(lines.lint.as_deref(), Some("Lint: off: off {cmd} 🐷."));
                register(tx, &k)
            })
            .unwrap();
        let pin = reg.opened.consumer;
        for kind in [Code, Lint] {
            assert_eq!(scalar(scratch, kind, STAMPS), 1);
            writer::snapshot(scratch, kind, |tx| {
                let raw: String = tx.query_row(
                    "SELECT value FROM meta WHERE key=?",
                    [format!(
                        "dev-surface:{}:s:main",
                        pin.key().identity().worktree_id
                    )],
                    |r| r.get(0),
                )?;
                assert_eq!(
                    squeal_json::parse(&raw).unwrap()[2],
                    pin.generation().0.as_str()
                );
                Ok(())
            })
            .unwrap();
        }
        assert_eq!(
            scalar(
                scratch,
                Lint,
                "SELECT count(*) FROM meta WHERE key='lint-told:other:s:main' AND value='unaltered'"
            ),
            1
        );
        assert_eq!(scalar(scratch, Code, AWAITED), 1);
    });
}

#[test]
fn reject_over_budget_line_or_prior_before_main() {
    with_owner(|owner, writers, scratch, k| {
        let wt = &k.identity().worktree_id;
        mark(
            writers,
            Lint,
            format!("lint-off:{wt}"),
            &"\"".repeat(32_768),
        );
        assert!(matches!(
            owner.plan_stop_sides(&k, 77, policy(), deadline()),
            Err(Refusal::TooLarge)
        ));
        mark(writers, Lint, format!("lint-off:{wt}"), "short");
        let wt = wt.clone();
        write(writers, Code, move |tx| {
            tx.execute(
                "WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i < 262145)
                INSERT INTO views SELECT ?,'s','main',i,'complexity','pass',20,'full',77 FROM n",
                [&wt],
            )?;
            Ok(())
        });
        assert!(owner.plan_stop_sides(&k, 77, policy(), deadline()).is_err());
        assert_eq!(scalar(scratch, Main, "SELECT count(*) FROM consumers"), 0);
        assert_eq!(scalar(scratch, Code, AWAITED), 0);
    });
}
