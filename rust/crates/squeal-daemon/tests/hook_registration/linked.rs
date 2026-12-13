use super::*;
use squeal_presence::DaemonView;

fn alive() -> Presence {
    let h = DaemonView::Alive {
        last_heartbeat_at: 20,
        short: None,
        stopping: None,
        late: None,
    };
    Presence {
        header: h.clone(),
        news: h,
        edit_down: None,
        rest: header::Rest::None,
        started: Some(5),
        version: Some(squeal_daemon::VERSION.into()),
        scanned: true,
    }
}

#[test]
fn one_session_two_roots_keep_distinct_presence_policy_and_owed_primers_until_end() {
    let (tmp, s, main) = fixture();
    git(
        &main.root,
        &[
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=a@example.invalid",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "fixture",
        ],
    );
    git(
        &main.root,
        &["worktree", "add", "-q", "--detach", "../linked"],
    );
    let linked = Settings {
        root: tmp.path().canonicalize().unwrap().join("linked"),
        ..main.clone()
    };
    let disabled = r#"{"complexity":{"enabled":false},"lint":{"enabled":false}}"#;
    fs::write(main.root.join("squeal.config.json"), settings::CONFIG).unwrap();
    fs::write(linked.root.join("squeal.config.json"), disabled).unwrap();
    let _guard = ServerGuard::acquire(&s).unwrap();
    let w = Writers::open(&s).unwrap();
    let owner = Owner::new(&s, &w, context::forget);
    let temp = tmp.path().canonicalize().unwrap().join("registration");
    fs::create_dir(&temp).unwrap();
    fs::set_permissions(&temp, fs::Permissions::from_mode(0o700)).unwrap();
    let env = environment(&s, &main, &temp).unwrap();
    let register = |root: &Path, hook: &Hook<Lifecycle>| {
        let inputs = Inputs {
            scratch: &s,
            env: &env,
            presence: alive(),
        };
        handle(&owner, &mut Offline, root, hook, 20, Some(inputs), end())
    };
    let start_main = start("startup");
    assert!(matches!(
        register(&linked.root, &start_main),
        Err(Refusal::Invalid)
    ));
    let LifecycleReply::Opened(g) = register(&main.root, &start_main).unwrap() else {
        panic!("main");
    };
    let first = resolve(&s, &key(&main, "main"));
    assert!(first.generation() == &g);
    let child = Hook {
        agent: "child".into(),
        ..start("startup")
    };
    before_engine(&s, &linked, |env| {
        handle(
            &owner,
            &mut Offline,
            &linked.root,
            &child,
            20,
            Some(inputs(&s, env)),
            end(),
        )
    })
    .unwrap();
    let second = resolve(&s, &key(&linked, "child"));
    assert!(second.generation() != &g);
    fs::write(main.root.join("squeal.config.json"), disabled).unwrap();
    let compact = register(&main.root, &start("compact")).unwrap();
    assert!(matches!(compact, LifecycleReply::Opened(kept) if kept == g));
    writer::snapshot(&s, StoreKind::Main, |tx| {
        let a = context::owed(tx, &first)?.unwrap();
        let b = context::owed(tx, &second)?.unwrap();
        assert!(a.primer && b.primer);
        assert_eq!(
            first.key().registration(tx)?.unwrap()["scanned"].as_i64(),
            Some(5)
        );
        assert!(second.key().registration(tx)?.unwrap()["scanned"].is_null());
        let kept = lifecycle::lines(tx, &first, "sq")?;
        let off = lifecycle::lines(tx, &second, "sq")?;
        assert!(kept.code.is_some() && kept.lint.is_some());
        assert!(off.code.is_none() && off.lint.is_none());
        Ok(())
    })
    .unwrap();
    let close = Hook {
        action: Lifecycle::EndSession {
            generation: Some(g),
        },
        ..start_main
    };
    let result = handle(&owner, &mut Offline, &main.root, &close, 21, None, end());
    assert!(matches!(result, Ok(LifecycleReply::Ended(1))));
    writer::snapshot(&s, StoreKind::Main, |tx| {
        assert!(!first.current(tx)? && !second.current(tx)?);
        let n: i64 = tx.query_row(
            "SELECT count(*) FROM meta WHERE key LIKE 'dev.hook-seed:%'
             OR key LIKE 'dev.lifecycle-lines:%'",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(n, 0);
        Ok(())
    })
    .unwrap();
    w.close().unwrap();
}
