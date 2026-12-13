//! 032-212. One child executes the real private Fast dispatch. Its Git
//! wrapper stops only while the lifetime witness is suspended.
use super::*;
use crate::{
    consumers::{Key, Slot},
    lifecycle::open_seeded,
    service::private,
    socket::{
        Request, Settings,
        native::{self, Operation, Reply},
    },
    writer::{self, Writers},
};
use squeal_hooks::{Action, Event, Harness, Hook, Lifecycle, LifecycleReply, Origin, Prepare};
use squeal_keys::digest::sha256_hex;
use squeal_store::{StoreKind, layout::worktree_id_of_real_path};
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

#[path = "../service/repo.rs"]
mod repo;
const TOKEN: &str = "abcdabcdabcdabcdabcdabcdabcdabcd";
const ROOT: &str = "SQUEAL_ENTRY_CHILD_ROOT";
fn end() -> Instant {
    Instant::now() + Duration::from_secs(2)
}
fn settings(root: &Path) -> Settings {
    Settings {
        root: root.into(),
        home: "/tmp".into(),
        git: "/usr/bin/git".into(),
        bundle: "/usr/bin/true".into(),
        node: "/usr/bin/true".into(),
        env: [
            ("PATH".into(), "/usr/bin:/bin".into()),
            ("GIT_NO_REPLACE_OBJECTS".into(), "1".into()),
        ]
        .into(),
    }
}
fn main_hook<T>(action: T) -> Hook<T> {
    Hook {
        harness: Harness::ClaudeCode,
        session: "s".into(),
        agent: "main".into(),
        action,
    }
}
fn dispatch(
    scratch: &Scratch,
    settings: Settings,
    op: Operation,
    event: Event,
    by: Instant,
) -> Result<Reply, crate::socket::Refusal> {
    let request = Request::Native {
        settings,
        op,
        hook: main_hook(Action::Prepare(Box::new(Prepare {
            generation: None,
            started_ms: 1,
            process: None,
            command: "sq".into(),
            skill: None,
            event,
        }))),
    };
    let (frame, held) = private::dispatch(scratch, TOKEN, &request, by)?;
    assert!(held.is_none());
    native::decode_reply(TOKEN, &request, &frame[4..]).unwrap()
}

fn preflight(root: &Path) {
    let scratch = Scratch::open(root).unwrap();
    let mut s = settings(root);
    s.git = root.parent().unwrap().join("git");
    let reply = with_private_entry(
        &scratch,
        end(),
        || false,
        |by| {
            dispatch(
                &scratch,
                s,
                Operation::Preflight,
                Event::Stop {
                    active: false,
                    guarded: false,
                },
                by,
            )
        },
    )
    .unwrap()
    .unwrap();
    assert!(matches!(
        reply,
        Reply::Prelude {
            eligible: true,
            stamp: Some(_)
        }
    ));
}

#[test]
fn slow_record_cannot_invalidate_fast_during_git() {
    if let Some(root) = std::env::var_os(ROOT) {
        return preflight(Path::new(&root));
    }
    let tmp = repo::repo();
    let base = tmp.path().canonicalize().unwrap();
    let root = base.join("repo");
    fs::write(
        root.join("squeal.config.json"),
        r#"{"stop":{"requireSlowSuite":true}}"#,
    )
    .unwrap();
    let scratch = Scratch::initialize(&root).unwrap();
    let guard = ServerGuard::acquire(&scratch).unwrap();
    Writers::open(&scratch).unwrap().close().unwrap();
    drop(guard);
    let start = main_hook(Lifecycle::Open {
        process: None,
        origin: Origin::Start {
            source: Some("resume".into()),
        },
    });
    let (None, Ok(LifecycleReply::Opened(g))) =
        open_seeded(&scratch, &settings(&root), None, start, end()).unwrap()
    else {
        panic!("expected registration")
    };
    let id = worktree_id_of_real_path(root.to_str().unwrap());
    let hash = sha256_hex(&[scratch.clone_id().as_bytes(), b"\0", id.as_bytes()]);
    let mark = scratch
        .socket()
        .unwrap()
        .with_file_name(format!("stop-{hash}.json"));
    let file = tempfile::NamedTempFile::new_in(mark.parent().unwrap()).unwrap();
    fs::write(file.path(), r#"{"at":5,"tree":"old"}"#).unwrap();
    file.persist_noclobber(&mark).unwrap();
    let git = base.join("git");
    fs::write(
        &git,
        r#"#!/bin/sh
umask 077
: > ../entered
i=0
while ! test -f ../released; do
    i=$((i+1)); test $i -lt 65 || exit 1
    sleep 0.01
done
exec /usr/bin/git "$@"
"#,
    )
    .unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o700)).unwrap();
    let mut fast = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", thread::current().name().unwrap(), "--nocapture"])
        .env_clear()
        .env(ROOT, &root)
        .spawn()
        .unwrap();
    repo::wait(|| fast.try_wait().unwrap().is_some() || base.join("entered").exists());
    assert!(
        scratch
            .socket()
            .unwrap()
            .with_extension("suspended")
            .exists()
    );
    // Spend a short contender's entire budget behind the Git barrier.
    let short = Instant::now() + Duration::from_millis(25);
    let error = with_private_entry(&scratch, short, || false, |_| panic!("entered during Git"));
    assert_eq!(error.unwrap_err().kind(), ErrorKind::TimedOut);
    assert!(Instant::now() >= short);
    fs::write(base.join("released"), "").unwrap();
    let by = end();
    let slow = with_private_entry(
        &scratch,
        by,
        || false,
        |limit| {
            assert_eq!(by, limit);
            assert!(!mark.exists(), "Slow admitted before Fast cleared the mark");
            dispatch(
                &scratch,
                settings(&root),
                Operation::RecordWait,
                Event::StopSlow { guarded: false },
                limit,
            )
        },
    )
    .unwrap()
    .unwrap();
    repo::wait(|| fast.try_wait().unwrap().is_some());
    assert!(matches!(slow, Reply::Prelude {eligible: false, stamp: Some(s)} if s.generation == g));
    writer::snapshot(&scratch, StoreKind::Main, |tx| {
        let c = Key::new(&id, "s", "main").unwrap().resolve(tx)?.unwrap();
        assert!(c.read(tx, Slot::StopWait)?.waits(Harness::ClaudeCode));
        Ok(())
    })
    .unwrap();
    assert!(fast.wait().unwrap().success());
}
