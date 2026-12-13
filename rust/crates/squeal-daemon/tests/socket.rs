use squeal_daemon::{VERSION, scratch::Scratch, socket::*};
use std::fs::{self, File};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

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

fn fixture() -> (tempfile::TempDir, Scratch, File) {
    let (tmp, scratch) = initialized();
    let lock = File::options()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(scratch.lifetime_lock().unwrap())
        .unwrap();
    lock.try_lock().unwrap();
    (tmp, scratch, lock)
}

fn soon() -> Instant {
    Instant::now() + Duration::from_secs(1)
}
struct Stub;
impl Handler for Stub {
    fn handle(&self, _: Request, _: Instant) -> Reply {
        Err(Refusal::Failed)
    }
}

#[test]
fn only_the_owner_replaces_stale_sockets_and_cleans_up_its_own() {
    let (_tmp, scratch, lock) = fixture();
    let path = scratch.socket().unwrap();
    let stale = UnixListener::bind(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let serve = |file| Server::bind(&scratch, file, Arc::new(Stub));
    assert!(serve(&lock).is_err());
    drop(stale);
    let other = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(scratch.lifetime_lock().unwrap())
        .unwrap();
    assert!(serve(&other).is_err());
    let server = serve(&lock).unwrap();
    let first = ping(&scratch, soon()).unwrap();
    assert_eq!(first.lifecycle, Lifecycle::Starting);
    assert_eq!(first.clone_id, scratch.clone_id());
    assert_eq!(first.version, VERSION);
    server.ready();
    assert_eq!(ping(&scratch, soon()).unwrap().lifecycle, Lifecycle::Ready);
    let launch = squeal_daemon::launch::Launch::new(std::path::Path::new("/must-not-start"));
    let joined = squeal_daemon::launch::ensure(&scratch, &launch, soon(), ping).unwrap();
    assert_eq!(joined.incarnation, first.incarnation);
    assert_eq!(joined.launched, None);
    server.stopping();
    assert_eq!(
        ping(&scratch, soon()).unwrap().lifecycle,
        Lifecycle::Stopping
    );
    server.close().unwrap();
    assert!(!path.exists());
    assert!(other.try_lock().is_err());
    let next = serve(&lock).unwrap();
    assert_ne!(
        ping(&scratch, soon()).unwrap().incarnation,
        first.incarnation
    );
    fs::remove_file(&path).unwrap();
    let _replacement = UnixListener::bind(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    assert!(next.close().is_err());
    assert!(UnixStream::connect(scratch.socket().unwrap()).is_ok());
    fs::remove_file(path).unwrap();
}

use squeal_json::object;
use squeal_store::repos::TestFileRef;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;

struct Service(mpsc::SyncSender<()>, std::sync::Mutex<mpsc::Receiver<()>>);
impl Handler for Service {
    fn handle(&self, request: Request, deadline: Instant) -> Reply {
        match request {
            Request::Register { settings, replace } => {
                assert!(replace == Some("ab".repeat(16)) && settings == settings_for("/primary/."));
                self.0.send(()).unwrap();
                self.1
                    .lock()
                    .unwrap()
                    .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                    .unwrap();
                Ok(object! {"registered"=>true})
            }
            Request::Status { root, files, .. } | Request::Refresh { root, files, .. } => {
                let mut status = object! {"revision"=>7,"root"=>root.to_str().unwrap()};
                if files {
                    status = object! {"summary"=>status,"files"=>vec!["test.js"]};
                }
                Ok(status)
            }
            Request::Run {
                root,
                files,
                registration,
                promote_ms,
            } => {
                assert_eq!(files, vec![TestFileRef::new("", "test.js")]);
                assert_eq!(root, PathBuf::from("/peer"));
                assert_eq!(promote_ms, 3000);
                assert_eq!(registration, "cd".repeat(16));
                Ok(object! {"queued"=>1})
            }
            Request::Unregister { .. } => Err(Refusal::NotRegistered),
            Request::Stats => Ok(object! {"writer"=>object!{"commits"=>5}}),
            Request::Hook { .. }
            | Request::HookLifecycle { .. }
            | Request::HookOpen { .. }
            | Request::Native { .. } => Err(Refusal::Unavailable),
            Request::Shutdown => Ok(object! {}),
        }
    }
}

fn settings_for(root: &str) -> Settings {
    Settings {
        root: root.into(),
        home: "/example".into(),
        git: "/bin/git".into(),
        node: "/bin/node".into(),
        bundle: "/test/bundle.cjs".into(),
        env: [
            ("PATH".into(), "/test".into()),
            ("KEY".into(), "private\nvalue".into()),
        ]
        .into(),
    }
}

#[test]
fn settings_compare_literal_session_inputs() {
    let original = settings_for("/tmp");
    assert!(original == original.clone());
    let paths: [fn(&mut Settings) -> &mut PathBuf; 5] = [
        |s: &mut Settings| &mut s.root,
        |s: &mut Settings| &mut s.home,
        |s: &mut Settings| &mut s.git,
        |s: &mut Settings| &mut s.node,
        |s: &mut Settings| &mut s.bundle,
    ];
    for path in paths {
        let mut changed = original.clone();
        path(&mut changed).push(".");
        assert!(original != changed);
    }
    let mut changed = original.clone();
    changed.env.insert("PATH".into(), "/test/.".into());
    assert!(original != changed);
}

#[test]
fn a_blocked_registration_does_not_hold_other_calls_or_ping() {
    let (_tmp, scratch, lock) = fixture();
    let (tx, started) = mpsc::sync_channel(1);
    let (release, rx) = mpsc::sync_channel(1);
    let server = Server::bind(&scratch, &lock, Arc::new(Service(tx, rx.into()))).unwrap();
    let pong = ping(&scratch, soon()).unwrap();
    let ask = |request| call(&scratch, &pong, &request, soon()).unwrap();
    assert_eq!(ask(Request::Stats), Err(Refusal::Unavailable));
    server.ready();
    thread::scope(|s| {
        let pending = s.spawn(|| {
            call(
                &scratch,
                &pong,
                &Request::Register {
                    settings: settings_for("/primary/."),
                    replace: Some("ab".repeat(16)),
                },
                Instant::now() + Duration::from_secs(5),
            )
            .unwrap()
        });
        started.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(ping(&scratch, soon()).unwrap().lifecycle, Lifecycle::Ready);
        assert_eq!(
            ask(Request::Status {
                registration: "cd".repeat(16),
                root: "/primary".into(),
                files: false
            })
            .unwrap(),
            object! {"revision"=>7,"root"=>"/primary"}
        );
        assert_eq!(
            ask(Request::Refresh {
                registration: "cd".repeat(16),
                root: "/peer".into(),
                files: true
            })
            .unwrap()["files"][0],
            "test.js"
        );
        assert_eq!(
            ask(Request::Run {
                registration: "cd".repeat(16),
                root: "/peer".into(),
                files: vec![TestFileRef::new("", "test.js")],
                promote_ms: 3000
            })
            .unwrap()["queued"],
            1
        );
        assert_eq!(ask(Request::Stats).unwrap()["writer"]["commits"], 5);
        assert_eq!(
            ask(Request::Unregister {
                registration: "cd".repeat(16),
                root: "/other".into()
            }),
            Err(Refusal::NotRegistered)
        );
        release.send(()).unwrap();
        assert_eq!(
            pending.join().unwrap().unwrap()["registered"],
            squeal_json::Value::Bool(true)
        );
    });
    ask(Request::Shutdown).unwrap();
    assert_eq!(
        ping(&scratch, soon()).unwrap().lifecycle,
        Lifecycle::Stopping
    );
    assert_eq!(ask(Request::Stats), Err(Refusal::Unavailable));
    server.close().unwrap();
}

#[path = "socket/continuation.rs"]
mod continuation;
#[path = "socket/hooks.rs"]
mod hooks;
#[path = "socket/native.rs"]
mod native;
#[path = "socket/open.rs"]
mod open;
#[path = "socket/pressure.rs"]
mod pressure;
#[path = "socket/protocol.rs"]
mod protocol;
