use super::*;
use crate::socket::{self, Handler, Server};
use squeal_hooks::{Generation, Harness, Origin};
use std::{fs, os::unix::fs::PermissionsExt, process::Command, sync::Arc};

fn initialized() -> (tempfile::TempDir, Scratch) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        Command::new("sh")
            .args(["-c", "umask 077; exec git init -q"])
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .current_dir(&root)
            .status()
            .unwrap()
            .success()
    );
    let scratch = Scratch::initialize(&root).unwrap();
    (tmp, scratch)
}
fn soon() -> Instant {
    Instant::now() + Duration::from_secs(2)
}
fn end() -> Hook<Lifecycle> {
    Hook {
        harness: Harness::Pi,
        session: "s".into(),
        agent: "main".into(),
        action: Lifecycle::EndSession { generation: None },
    }
}
fn request(root: &Path) -> Request {
    Request::HookLifecycle {
        root: root.into(),
        hook: end(),
    }
}

struct Stub;
impl Handler for Stub {
    fn handle(&self, _: Request, _: Instant) -> socket::Reply {
        panic!("joined another owner")
    }
}

#[test]
fn one_private_call_under_the_guard_without_a_joinable_server() {
    let (tmp, scratch) = initialized();
    let root = tmp.path().canonicalize().unwrap();
    let mut guard = ServerGuard::acquire(&scratch).unwrap();
    let socket = scratch.socket().unwrap();
    let open = Hook {
        action: Lifecycle::Open {
            process: None,
            origin: Origin::InTurn { primed: true },
        },
        ..end()
    };
    let generation = Generation(format!("g{}", "ab".repeat(16)));
    let req = Request::HookLifecycle {
        root: root.clone(),
        hook: open.clone(),
    };
    let result = socket::local_lifecycle(&scratch, &mut guard, req, soon(), |_, req| {
        assert!(matches!(req, Request::HookLifecycle { root: path, hook } if path == root && hook == open));
        assert!(!socket.exists());
        assert!(ServerGuard::acquire(&scratch).is_err());
        Ok(LifecycleReply::Opened(generation.clone()))
    }).unwrap().unwrap();
    assert!(result == LifecycleReply::Opened(generation.clone()));
    let mut close = |reply| {
        socket::local_lifecycle(&scratch, &mut guard, request(&root), soon(), |_, _| {
            Ok(reply)
        })
    };
    assert!(close(LifecycleReply::Opened(generation)).is_err());
    assert!(close(LifecycleReply::Ended(1)).unwrap().unwrap() == LifecycleReply::Ended(1));
    assert!(!socket.exists());
}

#[test]
fn private_call_requires_the_right_guard_an_absent_endpoint_and_time() {
    let (tmp, scratch) = initialized();
    let (foreign, other) = initialized();
    let root = tmp.path().canonicalize().unwrap();
    let mut guard = ServerGuard::acquire(&scratch).unwrap();
    let mut wrong = ServerGuard::acquire(&other).unwrap();
    let refuse = |guard: &mut ServerGuard, path: &std::path::Path, deadline| {
        assert!(
            socket::local_lifecycle(&scratch, guard, request(path), deadline, |_, _| panic!(
                "dispatched"
            ))
            .is_err()
        );
    };
    refuse(&mut wrong, &root, soon());
    refuse(&mut guard, &foreign.path().canonicalize().unwrap(), soon());
    refuse(&mut guard, &root, Instant::now());
    assert!(
        socket::local_lifecycle(&scratch, &mut guard, Request::Stats, soon(), |_, _| panic!(
            "dispatched"
        ))
        .is_err()
    );
    // Even an extra descriptor for the same lock cannot bypass the listener check.
    let cloned = guard.lifetime_file().try_clone().unwrap();
    let server = Server::bind(&scratch, &cloned, Arc::new(Stub)).unwrap();
    refuse(&mut guard, &root, soon());
    server.ready();
    refuse(&mut guard, &root, soon());
    assert_eq!(
        socket::ping(&scratch, soon()).unwrap().incarnation,
        server.incarnation()
    );
    server.close().unwrap();
}
