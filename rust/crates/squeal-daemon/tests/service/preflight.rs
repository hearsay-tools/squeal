use super::*;
use crate::service::faults::repo;
use crate::{
    allocator,
    launch::ServerGuard,
    service::{HistoryAccess, HistoryRequest},
    writer::{self, Completion, Job, Priority, Writer, Writers},
};
use squeal_hooks::{Action, Event, Harness, Hook, Prepare};
use squeal_keys::{digest::sha256_hex, files::worktree_id};
use squeal_store::StoreKind;
use std::{
    fs,
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

// The private entry normally runs alone. An unrelated libtest fork could
// otherwise inherit lifetime before exec and make the one-shot resume fail.
fn isolated() -> bool {
    use std::{env, process::Command};
    const MARKER: &str = "SQUEAL_TEST_PREFLIGHT_CHILD";
    if let Some(marker) = env::var_os(MARKER) {
        fs::create_dir(marker).unwrap();
        return false;
    }
    let tmp = tempfile::tempdir().unwrap();
    let marker = tmp.path().join("ran");
    let current = thread::current();
    let mut child = Command::new(env::current_exe().unwrap())
        .args(["--exact", current.name().unwrap(), "--nocapture"])
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env(MARKER, &marker)
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let by = Instant::now() + Duration::from_secs(15);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= by {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("private preflight test stalled");
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(child.wait().unwrap().success() && marker.is_dir());
    true
}

fn fixture() -> (tempfile::TempDir, Scratch, Settings) {
    let tmp = repo::repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let scratch = Scratch::initialize(&root).unwrap();
    let settings = Settings {
        root,
        home: "/tmp".into(),
        git: "/usr/bin/git".into(),
        node: "/usr/bin/true".into(),
        bundle: "/usr/bin/true".into(),
        env: [
            ("PATH".into(), "/usr/bin:/bin".into()),
            ("GIT_NO_REPLACE_OBJECTS".into(), "1".into()),
        ]
        .into(),
    };
    (tmp, scratch, settings)
}
fn hook(event: Event) -> Hook {
    Hook {
        harness: Harness::ClaudeCode,
        session: "session".into(),
        agent: "main".into(),
        action: Action::Prepare(Box::new(Prepare {
            generation: None,
            started_ms: 1,
            process: None,
            command: "squeal".into(),
            skill: None,
            event,
        })),
    }
}
fn end() -> Instant {
    Instant::now() + Duration::from_secs(5)
}
#[test]
fn initial_main_can_start_but_cannot_bootstrap_a_tool_call() {
    if isolated() {
        return;
    }
    let (_tmp, scratch, settings) = fixture();
    assert!(matches!(
        child(&scratch, &settings, &tool(), end()),
        Err(Refusal::NotRegistered)
    ));
    assert!(matches!(
        child(
            &scratch,
            &settings,
            &hook(Event::Start { source: None }),
            end()
        ),
        Ok(Child::Initial(Decision::Open))
    ));
    assert!(!consumers::has_store(&scratch).unwrap());
}

fn tool() -> Hook {
    hook(Event::PostToolBatch { edited: true })
}
fn id(s: &Settings) -> String {
    worktree_id(s.root.to_str().unwrap())
}
fn write(
    main: &Writer,
    run: impl Fn(&rusqlite::Transaction<'_>) -> rusqlite::Result<()> + Send + 'static,
) {
    let mut ticket = main
        .submit(Job::new("fixture", Priority::Edit, run))
        .unwrap();
    repo::wait(|| match ticket.poll() {
        None => false,
        Some(Completion::Committed(())) => true,
        Some(other) => panic!("{other:?}"),
    });
}
fn legacy(main: &Writer, s: &Settings, raw: &'static str) {
    let key = format!("daemon-stopped:{}", id(s));
    write(main, move |tx| {
        tx.execute(
            "INSERT OR REPLACE INTO meta(key,value) VALUES(?,?)",
            (&key, raw),
        )?;
        Ok(())
    });
}
fn stored(scratch: &Scratch, s: &Settings) -> Option<String> {
    use rusqlite::OptionalExtension;
    writer::snapshot(scratch, StoreKind::Main, |tx| {
        tx.query_row(
            "SELECT value FROM meta WHERE key=?",
            [format!("daemon-stopped:{}", id(s))],
            |row| row.get(0),
        )
        .optional()
    })
    .unwrap()
}
const OLD: &str = r#"{"at":5,"tree":"old"}"#;
const UNTIL: &str = r#"{"at":5,"tree":"old","untilStart":true}"#;
fn mark(scratch: &Scratch, s: &Settings, raw: &str) -> PathBuf {
    let hash = sha256_hex(&[scratch.clone_id().as_bytes(), b"\0", id(s).as_bytes()]);
    let path = scratch
        .socket()
        .unwrap()
        .with_file_name(format!("stop-{hash}.json"));
    let tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap()).unwrap();
    fs::write(tmp.path(), raw).unwrap();
    tmp.persist(&path).unwrap();
    path
}
fn wrapper(s: &mut Settings) {
    s.git = s.root.parent().unwrap().join("git");
    fs::write(&s.git, "#!/bin/sh\n: > ../entered\nwhile ! test -f ../released; do sleep 0.01; done\nexec /usr/bin/git \"$@\"\n").unwrap();
    fs::set_permissions(&s.git, fs::Permissions::from_mode(0o700)).unwrap();
}
fn during_git(s: &Settings, f: impl FnOnce()) {
    let parent = s.root.parent().unwrap();
    repo::wait(|| parent.join("entered").exists());
    f();
    fs::write(parent.join("released"), "").unwrap();
}

#[path = "preflight_peer.rs"]
mod peer;

#[test]
fn private_legacy_uses_the_same_guard_through_comparison() {
    if isolated() {
        return;
    }
    let (_tmp, scratch, s) = fixture();
    let guard = ServerGuard::acquire(&scratch).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    legacy(
        &writers.writer(StoreKind::Main),
        &s,
        r#"{"at":5,"tree":null}"#,
    );
    writers.close().unwrap();
    drop(guard);
    let run = |expected| {
        let Child::Ready(launch, mut owner) = child(&scratch, &s, &tool(), end()).unwrap() else {
            panic!()
        };
        assert!(launch.engine().is_none());
        owner
            .with_call(&s, &tool(), None, |ctx| {
                assert_eq!(ctx.history_presence()?.decision(), expected);
                assert_eq!(launch.eligible(ctx)?, expected == Decision::Open);
                Ok(())
            })
            .unwrap();
        owner.close().unwrap();
    };
    run(Decision::Stopped { until_start: false });
    let print = stored(&scratch, &s).unwrap();
    assert!(!print.contains("null"));
    run(Decision::Stopped { until_start: false });
    assert_eq!(stored(&scratch, &s), Some(print));
    fs::write(s.root.join("tracked"), "edit").unwrap();
    run(Decision::Open);
    assert_eq!(stored(&scratch, &s), None);
}

#[test]
fn private_ownership_can_turn_over_during_git_but_the_old_attempt_cannot_clear() {
    if isolated() {
        return;
    }
    let (_tmp, scratch, mut s) = fixture();
    wrapper(&mut s);
    let path = mark(&scratch, &s, OLD);
    thread::scope(|scope| {
        let call = scope.spawn(|| child(&scratch, &s, &hook(Event::Start { source: None }), end()));
        during_git(&s, || drop(ServerGuard::acquire(&scratch).unwrap()));
        assert!(call.join().unwrap().is_err());
    });
    assert_eq!(fs::read_to_string(&path).unwrap(), OLD);
    fs::remove_file(path).unwrap();
}

#[test]
fn initial_stop_and_untrusted_inputs_never_open_main() {
    if isolated() {
        return;
    }
    let (_tmp, scratch, mut s) = fixture();
    let mut h = hook(Event::SubagentStart { source: None });
    h.agent = "child".into();
    let path = mark(&scratch, &s, UNTIL);
    assert!(matches!(
        child(&scratch, &s, &h, end()),
        Ok(Child::Initial(Decision::Stopped { until_start: true }))
    ));
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(child(&scratch, &s, &h, end()).is_err());
    fs::remove_file(path).unwrap();
    assert!(child(&scratch, &s, &h, Instant::now()).is_err());
    s.root.push(".");
    assert!(child(&scratch, &s, &h, end()).is_err());
    assert!(!consumers::has_store(&scratch).unwrap());
}

#[test]
fn a_foreign_guard_is_rejected_before_an_existing_store_opens_writers() {
    let (_tmp, scratch, s) = fixture();
    let (_other, other, _) = fixture();
    let guard = ServerGuard::acquire(&other).unwrap();
    let local = ServerGuard::acquire(&scratch).unwrap();
    Writers::open(&scratch).unwrap().close().unwrap();
    drop(local);
    assert!(matches!(
        Owner::from_guard(&scratch, &s.root, end(), guard),
        Err(crate::receipts::PrivateError::Stale)
    ));
}
