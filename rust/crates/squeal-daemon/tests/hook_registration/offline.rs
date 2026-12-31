use super::*;

#[test]
fn offline_resume_uses_private_inputs_and_survives_lifetime_change() {
    if crate::isolate_handoff() {
        return;
    }
    let (_tmp, s, settings) = fixture();
    {
        let _guard = ServerGuard::acquire(&s).unwrap();
        let w = Writers::open(&s).unwrap();
        let root = settings.root.to_str().unwrap().to_string();
        write(&w, StoreKind::Main, move |tx| {
            let id = ledger::register(tx, &root, &format!("{root}/.git"), true, 1)?;
            tx.execute(
                r#"INSERT INTO revisions VALUES(?,1,1,NULL,0,'watch','[{"path":"first.ts"}]')"#,
                [&id],
            )?;
            tx.execute("INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES(1,'test','app','x','test',0,1)",[])?;
            tx.execute("INSERT INTO main.known_states(worktree_id,check_id,outcome,validity,summary) VALUES(?,1,'fail','current','old failure')",[&id])?;
            Ok(())
        });
        let wt = key(&settings, "main").identity().worktree_id.clone();
        let pass = format!("pass:{wt}");
        write(&w, StoreKind::Code, move |tx| {
            tx.execute(
                "INSERT INTO meta VALUES (?,?)",
                (&pass, r#"{"revision":1}"#),
            )?;
            Ok(())
        });
        write(&w, StoreKind::Lint, move |tx| {
            tx.execute(
                "INSERT INTO meta VALUES (?,?)",
                (format!("lint-off:{wt}"), "old reason"),
            )?;
            Ok(())
        });
        fs::write(settings.root.join("squeal.config.json"), settings::CONFIG).unwrap();
        w.close().unwrap();
    }
    let mut resume = start("resume");
    if let Lifecycle::Open { process, .. } = &mut resume.action {
        *process = Some(Process::Pid(std::process::id()));
    }
    let prior = lifecycle::OpenPrior::observe(&s, &settings, &resume).unwrap();
    let check = squeal_daemon::socket::OpenCheck::new(
        lifecycle::OpenTarget::Inactive { history: None },
        prior,
    );
    let (server, reply) =
        lifecycle::open_seeded(&s, &settings, None, check, resume, end()).unwrap();
    assert!(server.is_none());
    let reply = reply.unwrap();
    let LifecycleReply::Opened(generation) = reply else {
        panic!("expected registration");
    };
    // A concurrent git fixture can inherit the lock until exec. Only the
    // acquisition of lifetime may wait here, never replay the mutation.
    let deadline = end();
    let _next = loop {
        match ServerGuard::acquire(&s) {
            Ok(guard) => break guard,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(1));
            }
            Err(e) => panic!("{e}"),
        }
    };
    let w = Writers::open(&s).unwrap();
    let pin = resolve(&s, &key(&settings, "main"));
    assert!(pin.generation() == &generation);
    // Change all three stores before the next owner reads the debt.
    write(&w, StoreKind::Main, |tx| {
        tx.execute(
            "INSERT INTO revisions SELECT worktree_id,2,2,NULL,0,'watch','[]' FROM revisions",
            [],
        )?;
        tx.execute("DELETE FROM main.known_states", [])?;
        Ok(())
    });
    write(&w, StoreKind::Lint, |tx| {
        tx.execute(
            "UPDATE meta SET value='new reason' WHERE key LIKE 'lint-off:%'",
            [],
        )?;
        Ok(())
    });
    write(&w, StoreKind::Code, |tx| {
        tx.execute("DELETE FROM meta WHERE key LIKE 'pass:%'", [])?;
        Ok(())
    });
    writer::snapshot(&s, StoreKind::Main, |tx| {
        let owed = context::owed(tx, &pin)?.unwrap();
        assert!(!owed.primer);
        let at = pin.registered_at();
        assert_eq!(pin.view(tx)?.told(1).unwrap().told_at, at);
        let Some(squeal_text::daemon::Daemon::Down(h)) = &owed.seed.header.daemon else {
            panic!("a registration is not a running engine")
        };
        assert_eq!(h.starting_since, Some(at as f64));
        assert_eq!(
            pin.read(tx, consumers::Slot::Liveness)?.stored().unwrap()["startingSince"],
            at
        );
        assert!(
            pin.key()
                .registration(tx)?
                .unwrap()
                .get("scanned")
                .is_none()
        );
        #[cfg(target_os = "linux")]
        if squeal_presence::host::pid_namespace().is_some() {
            let p = pin.read(tx, consumers::Slot::Process)?;
            assert_eq!(
                p.stored().unwrap()["pid"].as_i64(),
                Some(i64::from(std::process::id()))
            );
        }
        let lines = lifecycle::lines(tx, &pin, "sq")?;
        let expected = concat!(
            "Complexity: 0 functions over 27; sq code lists them. ",
            "Coverage comes from Vitest, node:test and Jest runs only; ",
            "functions that only pytest tests run read not measured."
        );
        assert_eq!(lines.code.as_deref(), Some(expected));
        assert_eq!(lines.lint.as_deref(), Some("Lint: off: old reason."));
        let display = header::Display {
            command: &"sq".into(),
            zone: &squeal_text::zone::UTC,
        };
        let msg = owed
            .seed
            .render(
                &display,
                lines.code.map(Into::into).as_ref(),
                lines.lint.map(Into::into).as_ref(),
                10000,
            )
            .unwrap();
        let text = msg.as_str().unwrap();
        for part in [
            "registered at revision 1",
            "first.ts",
            "old failure",
            "stale",
            "over 27",
            "old reason",
        ] {
            assert!(text.contains(part), "{text}");
        }
        assert!(!text.contains("Known failures: 1"));
        Ok(())
    })
    .unwrap();
    let owner = Owner::new(&s, &w, context::forget);
    before_engine(&s, &settings, |env| {
        let repeat = |pin: &Pin| {
            open(
                &owner,
                &mut Offline,
                Open::Repeat(pin),
                Harness::ClaudeCode,
                None,
                pin.registered_at() + 1,
                inputs(&s, env),
                end(),
            )
        };
        let new = repeat(&pin)?.unwrap().consumer;
        assert!(new.generation() != pin.generation());
        assert!(matches!(repeat(&pin), Err(Refusal::Conflict)));
        let clear = writer::snapshot(&s, StoreKind::Main, |tx| {
            assert!(context::owed(tx, &pin).is_err());
            let debt = context::owed(tx, &new)?.unwrap();
            assert!(!debt.primer && debt.seed.known.is_empty());
            assert_eq!(
                lifecycle::lines(tx, &new, "sq")?.lint.as_deref(),
                Some("Lint: off: new reason.")
            );
            Ok(debt.clear)
        })
        .unwrap();
        let paid = new.clone();
        write(&w, StoreKind::Main, move |tx| {
            assert!(consumers::apply(tx, std::slice::from_ref(&clear))?);
            context::forget(tx, &paid)?;
            lifecycle::forget_lines(tx, &paid)
        });
        assert!(repeat(&new)?.is_none());
        Ok(())
    })
    .unwrap();
    w.close().unwrap();
}
