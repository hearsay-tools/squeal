use rusqlite::{Result as Sql, Transaction};
use squeal_daemon::{
    consumers::{self, Key, Pin},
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

#[path = "hook_registration/kept.rs"]
mod kept;
#[path = "hook_registration/linked.rs"]
mod linked;
#[path = "hook_registration/offline.rs"]
mod offline;
#[path = "hook_registration/stop.rs"]
mod stop;
