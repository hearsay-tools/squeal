use rusqlite::{Result as Sql, Transaction};
use squeal_daemon::{
    consumers::{self, Key, Pin, Slot},
    context::{self, Presence},
    hook_registration::{Inputs, before_engine, environment, handle, open, sides},
    launch::ServerGuard,
    ledger,
    lifecycle::{self, Offline, Open, Owner},
    scratch::Scratch,
    socket::{Refusal, Settings},
    writer::{self, Completion, Job, Priority, Writers},
};
use squeal_hooks::{Harness, Hook, Lifecycle, LifecycleReply, Origin, Process, header};
use squeal_presence::Down;
use squeal_store::{StoreKind, layout::worktree_id_of_real_path};
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

fn git(root: &Path, args: &[&str]) {
    assert!(
        Command::new("sh")
            .args(["-c", "umask 077; exec git \"$@\"", "git"])
            .args(args)
            .current_dir(root)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .status()
            .unwrap()
            .success()
    );
}

fn fixture() -> (tempfile::TempDir, Scratch, Settings) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap().join("main");
    fs::create_dir(&root).unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    git(&root, &["init", "-q"]);
    let scratch = Scratch::initialize(&root).unwrap();
    let settings = Settings {
        root,
        home: "/synthetic/home".into(),
        git: "/absent/git".into(),
        node: "/absent/node".into(),
        bundle: "/absent/bundle".into(),
        env: [("TMPDIR".into(), "/untrusted".into())].into(),
    };
    (tmp, scratch, settings)
}

fn start(source: &str) -> Hook<Lifecycle> {
    Hook {
        harness: Harness::ClaudeCode,
        session: "s".into(),
        agent: "main".into(),
        action: Lifecycle::Open {
            process: None,
            origin: Origin::Start {
                source: Some(source.into()),
            },
        },
    }
}
fn end() -> Instant {
    Instant::now() + Duration::from_secs(5)
}

fn inputs<'a>(scratch: &'a Scratch, env: &'a WorktreeEnv) -> Inputs<'a> {
    Inputs {
        scratch,
        env,
        presence: Presence::down(Down::default()),
    }
}

fn key(settings: &Settings, agent: &str) -> Key {
    Key::new(
        &worktree_id_of_real_path(settings.root.to_str().unwrap()),
        "s",
        agent,
    )
    .unwrap()
}

fn write(w: &Writers, kind: StoreKind, f: impl Fn(&Transaction<'_>) -> Sql<()> + Send + 'static) {
    let mut ticket = w
        .writer(kind)
        .submit(Job::new("fixture", Priority::Edit, f))
        .unwrap();
    let deadline = end();
    loop {
        if let Some(result) = ticket.poll() {
            assert!(matches!(result, Completion::Committed(())), "{result:?}");
            return;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn resolve(s: &Scratch, key: &Key) -> Pin {
    writer::snapshot(s, StoreKind::Main, |tx| key.resolve(tx))
        .unwrap()
        .unwrap()
}

#[path = "hook_registration/inputs.rs"]
mod settings;

#[test]
fn end_needs_no_engine_or_settings_but_open_does() {
    let (_tmp, s, settings) = fixture();
    let _guard = ServerGuard::acquire(&s).unwrap();
    let writers = Writers::open(&s).unwrap();
    let owner = Owner::new(&s, &writers, context::forget);
    let mut hook = start("startup");
    let run = |hook: &Hook<Lifecycle>| {
        handle(&owner, &mut Offline, &settings.root, hook, 12, None, end())
    };
    assert!(matches!(run(&hook), Err(Refusal::NotRegistered)));
    hook.action = Lifecycle::EndSession { generation: None };
    assert!(matches!(run(&hook), Ok(LifecycleReply::Ended(1))));
    writers.close().unwrap();
}

#[test]
fn offline_resume_uses_private_inputs_and_survives_lifetime_change() {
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
            tx.execute("INSERT INTO known_states(worktree_id,check_id,outcome,validity,summary) VALUES(?,1,'fail','current','old failure')",[&id])?;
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
    let reply = lifecycle::call(
        &s,
        &settings.root,
        resume,
        end(),
        context::forget,
        |owner, root, hook, deadline| {
            before_engine(&s, &settings, |env| {
                let inputs = Inputs {
                    scratch: &s,
                    env,
                    presence: Presence::down(Down::default()),
                };
                handle(
                    owner,
                    &mut Offline,
                    &root,
                    &hook,
                    12,
                    Some(inputs),
                    deadline,
                )
            })
        },
    )
    .unwrap()
    .unwrap();
    let LifecycleReply::Opened(generation) = reply else {
        panic!("expected registration");
    };
    let _next = ServerGuard::acquire(&s).unwrap();
    let w = Writers::open(&s).unwrap();
    let pin = resolve(&s, &key(&settings, "main"));
    assert!(pin.generation() == &generation);
    // Change all three stores before the next owner reads the debt.
    write(&w, StoreKind::Main, |tx| {
        tx.execute(
            "INSERT INTO revisions SELECT worktree_id,2,2,NULL,0,'watch','[]' FROM revisions",
            [],
        )?;
        tx.execute("DELETE FROM known_states", [])?;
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
        assert_eq!(pin.registered_at(), 12);
        #[cfg(target_os = "linux")]
        if squeal_presence::host::pid_namespace().is_some() {
            let p = pin.read(tx, Slot::Process)?;
            assert_eq!(p.stored().unwrap()["pid"].as_i64(), Some(i64::from(std::process::id())));
        }
        let lines = lifecycle::lines(tx, &pin, "sq")?;
        assert_eq!(lines.code.as_deref(), Some("Complexity: 0 functions over 27; sq code lists them. Coverage comes from Vitest, node:test and Jest runs only; functions that only pytest tests run read not measured."));
        assert_eq!(lines.lint.as_deref(), Some("Lint: off: old reason."));
        let display = header::Display {command: &"sq".into(), zone: &squeal_text::zone::UTC};
        let msg = owed.seed.render(&display, lines.code.map(Into::into).as_ref(), lines.lint.map(Into::into).as_ref(), 10000).unwrap();
        let text = msg.as_str().unwrap();
        for part in ["registered at revision 1", "first.ts", "old failure", "stale", "over 27", "old reason"] {
            assert!(text.contains(part), "{text}");
        }
        assert!(!text.contains("Known failures: 1"));
        Ok(())
    }).unwrap();
    let owner = Owner::new(&s, &w, context::forget);
    before_engine(&s, &settings, |env| {
        let repeat = |pin: &Pin| {
            open(
                &owner,
                &mut Offline,
                Open::Repeat(pin),
                Harness::ClaudeCode,
                None,
                12,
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

#[path = "hook_registration/stop.rs"]
mod stop;
