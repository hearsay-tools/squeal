use super::*;

#[test]
fn unchanged_lines_and_destination_do_not_prove_the_producers() {
    let (_tmp, s, _guard, w, e) = fixture();
    let k = setup(&w, &e);
    producers(&w, &k);
    let owner = Owner::new(&s, &w, |_, _| Ok(()));
    owner
        .exclusive(deadline(), || {
            for (side, update) in [
                (Code, "UPDATE checks SET qualified_name='new' WHERE id=6"),
                (Code, "UPDATE transitions SET revision=3 WHERE check_id=7"),
                (
                    Code,
                    r#"UPDATE meta SET value='{"revision":4}' WHERE key LIKE 'pass:%'"#,
                ),
                (
                    Lint,
                    "UPDATE states SET judged_fingerprint='G' WHERE check_id=6",
                ),
                (Lint, "UPDATE states SET judged_key='K2' WHERE check_id=6"),
                (Lint, "UPDATE transitions SET revision=3 WHERE check_id=6"),
                (Lint, "UPDATE checks SET path='different.js' WHERE id=11"),
            ] {
                let plan = owner.plan_stop_sides(&k, 50, sides(), deadline())?;
                plan.decision_evidence(&s, COMMAND)?;
                sql(&w, side, update.into());
                assert!(
                    matches!(plan.decision_evidence(&s, COMMAND), Err(Refusal::Conflict)),
                    "{update}"
                );
                let old = plan.render(COMMAND)?;
                let next = owner
                    .plan_stop_sides(&k, 50, sides(), deadline())?
                    .render(COMMAND)?;
                assert_eq!((old.code, old.lint), (next.code, next.lint));
            }
            assert_eq!(count(&s, Main, "SELECT count(*) FROM consumers"), 0);
            Ok(())
        })
        .unwrap();
    w.close().unwrap();
}

#[test]
fn bad_or_disabled_inputs_never_supply_false_clean_evidence() {
    let (_tmp, s, _guard, w, e) = fixture();
    let key = setup(&w, &e);
    producers(&w, &key);
    let owner = Owner::new(&s, &w, |_, _| Ok(()));
    owner
        .exclusive(deadline(), || {
            let plan = owner.plan_stop_sides(&key, 50, sides(), deadline())?;
            sql(&w, Code, "UPDATE counts SET functions='broken'".into());
            assert!(matches!(
                plan.decision_evidence(&s, COMMAND),
                Err(Refusal::Failed)
            ));
            assert!(matches!(
                owner.plan_stop_sides(&key, 50, sides(), deadline()),
                Err(Refusal::Failed)
            ));
            let disabled = Sides {
                code: None,
                lint: false,
                not_measured: vec![],
            };
            let ext = external(&s, &e);
            let enabled = Policy::read(&e, &ext, &sides()).unwrap();
            let off = Policy::read(&e, &ext, &disabled).unwrap();
            let plan = owner.plan_stop_sides(&key, 50, disabled, deadline())?;
            let evidence = plan.decision_evidence(&s, COMMAND)?;
            let refused = plan.register::<()>(COMMAND, move |tx, _| {
                let pin =
                    consumers::open_at_stop(tx, &key, &consumers::Facts::new(50, Harness::Codex))?
                        .unwrap();
                history(tx, &pin, &ext, &off)?.attach_sides(&evidence)?;
                assert!(
                    history(tx, &pin, &ext, &enabled)?
                        .attach_sides(&evidence)
                        .is_err()
                );
                Err(rusqlite::Error::InvalidQuery)
            });
            assert!(matches!(refused, Err(Refusal::Failed)));
            assert_eq!(count(&s, Main, "SELECT count(*) FROM consumers"), 0);
            Ok(())
        })
        .unwrap();
    w.close().unwrap();
}

#[test]
fn missing_side_at_recheck_does_not_create_a_database_or_return_empty_evidence() {
    let (tmp, s, _guard, w, e) = fixture();
    let key = setup(&w, &e);
    let owner = Owner::new(&s, &w, |_, _| Ok(()));
    owner
        .exclusive(deadline(), || {
            let plan = owner.plan_stop_sides(&key, 50, sides(), deadline())?;
            w.close().unwrap();
            // Fault injection only after all writers and snapshots have closed.
            let db = s.database(Lint).unwrap();
            fs::rename(&db, tmp.path().join("withheld")).unwrap();
            assert!(matches!(
                plan.decision_evidence(&s, COMMAND),
                Err(Refusal::Failed)
            ));
            assert!(!db.exists());
            Ok(())
        })
        .unwrap();
}

#[test]
fn a_later_input_stays_untold_even_when_it_arrives_before_main() {
    let (_tmp, s, _guard, w, e) = fixture();
    let key = setup(&w, &e);
    producers(&w, &key);
    let owner = Owner::new(&s, &w, |_, _| Ok(()));
    let ext = Arc::new(external(&s, &e));
    let policy = Arc::new(Policy::read(&e, &ext, &sides()).unwrap());
    owner
        .exclusive(deadline(), || {
            let plan = owner.plan_stop_sides(&key, 50, sides(), deadline())?;
            let evidence = plan.decision_evidence(&s, COMMAND)?;
            // A later failure at the same own revision is not in this seed.
            let id = &key.identity().worktree_id;
            sql(
                &w,
                Lint,
                format!(
                    r#"UPDATE states SET judged_fingerprint='G' WHERE check_id=6;
            INSERT INTO transitions VALUES(NULL,'{id}',6,'fail-changed',
                '[{{"rule":"new","message":"bad"}}]','[]',2,51);"#
                ),
            );
            let main_policy = policy.clone();
            let main_ext = ext.clone();
            let result = plan.register(COMMAND, move |tx, _| {
                let captured = consumers::Facts::new(50, Harness::Codex);
                let consumer = consumers::open_at_stop(tx, &key, &captured)?.unwrap();
                let mut facts = history(tx, &consumer, &main_ext, &main_policy)?;
                facts.attach_sides(&evidence)?;
                assert!(facts.required().untold_lint.is_empty());
                let opened = Opened {
                    consumer,
                    kept: false,
                    removed: vec![],
                };
                Ok(Registered {
                    opened,
                    data: Some(()),
                })
            })?;
            let pin = result.opened.consumer;
            let mut facts =
                writer::snapshot(&s, Main, |tx| history(tx, &pin, &ext, &policy)).unwrap();
            facts.probe_sides(&s, 51, COMMAND);
            assert_eq!(facts.required().untold_lint, ["last"]);
            assert_eq!(facts.sides.untold[0].path, "file6.js");
            Ok(())
        })
        .unwrap();
    w.close().unwrap();
}

#[test]
fn the_new_crossing_lookup_is_bounded_before_copying_counts() {
    let (_tmp, s, _guard, w, e) = fixture();
    let key = setup(&w, &e);
    producers(&w, &key);
    let owner = Owner::new(&s, &w, |_, _| Ok(()));
    owner
        .exclusive(deadline(), || {
            // Valid array, just the whitespace would fill the entire producer budget.
            sql(
                &w,
                Code,
                "UPDATE counts SET functions=printf('[%134217728s]', '')".into(),
            );
            assert!(matches!(
                owner.plan_stop_sides(&key, 50, sides(), deadline()),
                Err(Refusal::Failed)
            ));
            assert_eq!(count(&s, Main, "SELECT count(*) FROM consumers"), 0);
            Ok(())
        })
        .unwrap();
    w.close().unwrap();
}
