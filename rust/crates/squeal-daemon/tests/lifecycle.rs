use rusqlite::{Result as Sql, Transaction};
use squeal_daemon::{
    consumers::{self, Facts, Key, Opened, Pin, Slot},
    launch::ServerGuard,
    lifecycle::{self, Fence, Open, Owner, Scope, Seed, Sides},
    scratch::Scratch,
    socket::Refusal,
    surfaces::Complexity,
    writer::{self, Job, Priority, Writers},
};
use squeal_hooks::{Harness, Hook, Lifecycle, LifecycleReply, Origin};
use squeal_store::{StoreKind, layout::worktree_id_of_real_path};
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

fn fixture() -> (tempfile::TempDir, Scratch) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    git(&root, &["init", "-q"]);
    let scratch = Scratch::initialize(&root).unwrap();
    (tmp, scratch)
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

fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(5)
}

#[test]
fn zero_byte_init_is_not_a_prior_store() {
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let result = lifecycle::call(
        &scratch,
        &root,
        start("resume"),
        deadline(),
        |_, _| Ok(()),
        |_, _, _, _| panic!("no writer"),
    );
    assert!(matches!(result, Ok(Ok(LifecycleReply::Miss))));
    assert!(!consumers::has_store(&scratch).unwrap());
    let _guard = owner::acquire(&scratch);
    Writers::open(&scratch).unwrap().close().unwrap();
}

struct Header;
impl Seed for Header {
    type Data = i64;
    fn read(&self, tx: &Transaction<'_>, key: &Key) -> Sql<(Facts, i64)> {
        let count = tx.query_row(
            "SELECT count(*) FROM consumers WHERE worktree_id=?",
            [&key.identity().worktree_id],
            |r| r.get(0),
        )?;
        Ok((Facts::new(77, Harness::ClaudeCode), count))
    }
    fn save(&self, tx: &Transaction<'_>, opened: &Opened, data: &i64) -> Sql<()> {
        assert!(opened.consumer.current(tx)?);
        tx.execute(
            "INSERT INTO meta VALUES (?,?)",
            (format!("header:{}", opened.consumer.generation().0), data),
        )?;
        Ok(())
    }
}
fn forget(tx: &Transaction<'_>, pin: &Pin) -> Sql<()> {
    assert_eq!(
        tx.execute(
            "DELETE FROM meta WHERE key=?",
            [format!("header:{}", pin.generation().0)]
        )?,
        1
    );
    Ok(())
}
fn sides() -> Sides {
    Sides {
        code: Some(Complexity {
            threshold: 20,
            max_file_bytes: 10000,
        }),
        not_measured: vec!["fixture".into()],
        lint: true,
    }
}
fn key(root: &Path, session: &str, agent: &str) -> Key {
    Key::new(
        &worktree_id_of_real_path(root.to_str().unwrap()),
        session,
        agent,
    )
    .unwrap()
}
fn write(
    writers: &Writers,
    kind: StoreKind,
    f: impl Fn(&Transaction<'_>) -> Sql<()> + Send + 'static,
) {
    let mut ticket = writers
        .writer(kind)
        .submit(Job::new("fixture", Priority::Edit, f))
        .unwrap();
    let end = deadline();
    loop {
        if let Some(result) = ticket.poll() {
            assert!(
                matches!(result, writer::Completion::Committed(())),
                "{result:?}"
            );
            return;
        }
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(1));
    }
}
#[test]
fn header_lines_are_guarded_by_generation_with_only_typed_command_holes() {
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let _guard = ServerGuard::acquire(&scratch).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let wt = key(&root, "s", "main").identity().worktree_id.clone();
    write(&writers, StoreKind::Code, move |tx| {
        tx.execute(
            "INSERT INTO meta VALUES (?,?)",
            (format!("pass:{wt}"), r#"{"revision":1}"#),
        )?;
        Ok(())
    });
    let wt = key(&root, "s", "main").identity().worktree_id.clone();
    write(&writers, StoreKind::Lint, move |tx| {
        tx.execute(
            "INSERT INTO meta VALUES (?,?)",
            (format!("lint-off:{wt}"), "{cmd} fixture"),
        )?;
        Ok(())
    });
    let owner = Owner::new(&scratch, &writers, forget);
    let register = || {
        owner
            .open(
                &root,
                Open::Request(&start("startup")),
                Header,
                sides(),
                &mut lifecycle::Offline,
                deadline(),
            )
            .unwrap()
            .unwrap()
    };
    let first = register();
    assert_eq!(first.data, Some(0));
    let second = register();
    assert_eq!(second.data, Some(1));
    writer::snapshot(&scratch, StoreKind::Main, |tx| {
        assert!(lifecycle::lines(tx, &first.opened.consumer, "bad").is_err());
        let lines = lifecycle::lines(tx, &second.opened.consumer, "'current'")?;
        assert!(
            lines
                .code
                .unwrap()
                .starts_with("Complexity: 0 functions over 20; 'current' code lists them.")
        );
        assert_eq!(lines.lint.as_deref(), Some("Lint: off: {cmd} fixture."));
        Ok(())
    })
    .unwrap();
    writers.close().unwrap();
}

#[path = "lifecycle/departure.rs"]
mod departure;

#[path = "lifecycle/owner.rs"]
mod owner;

#[path = "lifecycle/fence.rs"]
mod fence;

#[path = "lifecycle/stop_sides.rs"]
mod stop_sides;

#[path = "lifecycle/guarded.rs"]
mod guarded;
