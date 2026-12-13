use super::*;
use daemon::{launch::ServerGuard, ledger, scratch::Scratch, surfaces, writer::Writers};
use squeal_store::StoreKind;
use std::{fs, os::unix::fs::PermissionsExt, process::Command};

#[test]
fn no_engine_preserves_scan_bound_and_separates_side_recheck_from_conditional_write() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        Command::new("/bin/sh")
            .args(["-c", "umask 077; exec /usr/bin/git init -q"])
            .env_clear()
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .current_dir(&root)
            .status()
            .unwrap()
            .success()
    );
    fs::write(
        root.join("squeal.config.json"),
        r#"{"complexity":{"enabled":false},"lint":{"enabled":true,"blocking":true},
           "checks":[{"name":"required","lint":true,"at":"stop"}]}"#,
    )
    .unwrap();
    let scratch = Scratch::initialize(&root).unwrap();
    let _guard = ServerGuard::acquire(&scratch).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let main = writers.writer(StoreKind::Main);
    let lint = writers.writer(StoreKind::Lint);
    let s = settings(&root);
    let pin = commit(
        &main,
        Job::new("root", Priority::Edit, move |tx| {
            let root = root.to_str().unwrap();
            let id = ledger::register(tx, root, &format!("{root}/.git"), true, 1)?;
            let key = consumers::Key::new(&id, "s", "main")?;
            let pin =
                consumers::open_at_stop(tx, &key, &consumers::Facts::new(1, Harness::ClaudeCode))?
                    .unwrap();
            tx.execute(
                "INSERT INTO revisions VALUES(?,1,5,NULL,0,'start','[]')",
                [&id],
            )?;
            tx.execute(
                r#"INSERT INTO revisions VALUES(?,2,6,NULL,0,'watch','[{"path":"edited.ts"}]')"#,
                [&id],
            )?;
            Ok(pin)
        }),
    );
    let target = surfaces::Target {
        consumer: pin.key().identity().clone(),
        generation: pin.generation().clone(),
    };
    commit(&lint, surfaces::seed_lint(target, 1, "sq".into()));
    let id = pin.key().identity().worktree_id.clone();
    commit(
        &lint,
        Job::new("root", Priority::Edit, move |tx| {
            tx.execute("INSERT INTO checks VALUES(1,'later.ts','eslint')", [])?;
            tx.execute(
                "INSERT INTO states VALUES (?,1,'pending',NULL,NULL,NULL,NULL,NULL,0,NULL,100)",
                [&id],
            )
        }),
    );
    let down = || Presence::down(squeal_presence::Down::default());
    daemon::hook_registration::before_engine(&scratch, &s, |env| {
        let command = "sq".into();
        let req = Request {
            endpoint: false,
            ..request(&pin, &command)
        };
        req.observe(
            &scratch,
            Mode::History(env),
            down(),
            Plan::Both(news(Event::Stop)),
            |step| {
                let facts = step.facts.as_ref().unwrap();
                assert!(!facts.fresh && !facts.view(None).endpoint);
                assert_eq!(facts.view(None).edits.since, Some(0));
                assert_eq!(facts.code_bound().unwrap().since, 1.);
                assert_eq!(facts.required().open_lint, ["required"]);
                assert!(step.delta.as_ref().unwrap().missing.is_empty());
                step.recheck()?;
                commit(
                    &lint,
                    Job::new("root", Priority::Edit, |tx| {
                        tx.execute("DELETE FROM states WHERE check_id=1", [])
                    }),
                );
                assert_eq!(
                    step.recheck().unwrap_err().to_string(),
                    "Stop side evidence changed"
                );
                Ok(())
            },
        )
        .unwrap();
        let guard = req
            .observe(&scratch, Mode::History(env), down(), Plan::Facts, |step| {
                assert!(step.facts.as_ref().unwrap().required().open_lint.is_empty());
                assert!(step.delta.is_none());
                step.recheck()?;
                Ok(step.guard)
            })
            .unwrap();
        // No watcher or engine can change the revision in this fixture.
        let probe = || guard.external().existing(&scratch, &pin, end()).unwrap();
        let before = probe();
        assert!(before == probe());
        fs::write(env.root().join("edited.ts"), "export {}").unwrap();
        assert!(before != probe());
        let pin = pin.clone();
        commit(
            &main,
            Job::new("root", Priority::Edit, move |tx| {
                assert!(guard.revalidate(tx)?);
                let change = consumers::Change::StopWait(Harness::ClaudeCode);
                assert!(consumers::apply(tx, &[pin.patch(tx, change)?])?);
                assert!(!guard.revalidate(tx)?);
                Ok(())
            }),
        );
        Ok(())
    })
    .unwrap();
    writers.close().unwrap();
}
