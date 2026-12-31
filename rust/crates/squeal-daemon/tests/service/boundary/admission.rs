use super::*;

fn write(
    f: &Fixture,
    check: impl Fn(&rusqlite::Transaction<'_>, &Key) -> rusqlite::Result<()> + Send + 'static,
) {
    let wt = squeal_store::layout::worktree_id_of_real_path(f.settings.root.to_str().unwrap());
    let key = Key::new(&wt, "s", "main").unwrap();
    let mut ticket = f
        .writers
        .as_ref()
        .unwrap()
        .writer(StoreKind::Main)
        .submit(Job::new(wt, Priority::Edit, move |tx| check(tx, &key)))
        .unwrap();
    wait(|| match ticket.poll() {
        None => false,
        Some(writer::Completion::Committed(())) => true,
        Some(
            writer::Completion::RolledBack { error, .. } | writer::Completion::Ambiguous(error),
        ) => panic!("{error}"),
    });
}

#[test]
fn projection_requires_an_unchanged_turn_debt_seed_and_both_lines() {
    let f = Fixture::new();
    let h = Harness::ClaudeCode;
    open(&f.service, &f.settings);
    write(&f, move |tx, key| {
        let c = key.resolve(tx)?.unwrap();
        let display = header::Display {
            command: &"sq".into(),
            zone: &squeal_text::zone::UTC,
        };
        let prepare = |max| {
            crate::delivery::Prepared::registration(
                tx,
                &c,
                h,
                &display,
                None,
                crate::delivery::Budget::Shared(max),
            )
        };
        assert!(prepare(1).is_err());
        let (_, guard) = prepare(header::MESSAGE_CAP)?;
        // Independent mutations of the same unpaid generation. Even equivalent
        // JSON in the seed is not the record that was admitted.
        for change in [
            "UPDATE meta SET value='{}' WHERE key LIKE 'registration-owed:%'",
            "UPDATE meta SET value=value||' ' WHERE key LIKE 'dev.hook-seed:%'",
            r#"UPDATE meta SET value='[["new code",null,false],null]' WHERE key LIKE 'dev.lifecycle-lines:%'"#,
            r#"UPDATE meta SET value='[null,["new lint",null,false]]' WHERE key LIKE 'dev.lifecycle-lines:%'"#,
        ] {
            assert!(guard.revalidate(tx, &display)?);
            tx.execute_batch("SAVEPOINT admission")?;
            assert_eq!(tx.execute(change, [])?, 1);
            assert!(!guard.revalidate(tx, &display)?);
            tx.execute_batch("ROLLBACK TO admission; RELEASE admission")?;
        }
        assert!(guard.revalidate(tx, &display)?);
        c.advance_turn(tx)?;
        assert!(!guard.revalidate(tx, &display)?);
        Ok(())
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn failed_cut_refuses_instead_of_offering_the_recorded_header() {
    let (f, id) = live();
    run(&f, &id, FAIL);
    let start = resume(&f);
    write(&f, |tx, _| {
        assert_eq!(
            tx.execute(
                "UPDATE main.known_states SET outcome='pass' WHERE outcome='fail'",
                []
            )?,
            1
        );
        Ok(())
    });
    assert!(call(&f, &id, start).is_err());
    assert_eq!(owed(&f, "main"), Some(false));
}
