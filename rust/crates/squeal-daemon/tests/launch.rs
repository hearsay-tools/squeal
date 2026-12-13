use squeal_daemon::{
    VERSION,
    launch::{Launch, Lifecycle, Ping, ServerGuard, ensure},
    scratch::Scratch,
};
use std::{
    fs::{self, File},
    io,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

// A fork in another libtest thread can keep our flock alive until exec,
// even with CLOEXEC. Give immediate lock observations a private fd table.
fn ran_in_child() -> bool {
    use std::{env, thread};
    const MARKER: &str = "SQUEAL_TEST_LAUNCH_ISOLATED";
    if let Some(marker) = env::var_os(MARKER) {
        fs::create_dir(marker).unwrap();
        return false;
    }

    let dir = tempfile::tempdir().unwrap();
    let marker = dir.path().join("entered");
    let current = thread::current();
    let name = current.name().unwrap();
    let pass = [
        "PATH",
        "TMPDIR",
        "XDG_RUNTIME_DIR",
        "DBUS_SESSION_BUS_ADDRESS",
    ];
    let mut child = Command::new(env::current_exe().unwrap())
        .args(["--exact", name, "--include-ignored", "--nocapture"])
        .env_clear()
        .envs(
            pass.into_iter()
                .filter_map(|k| env::var_os(k).map(|v| (k, v))),
        )
        .env(MARKER, &marker)
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let bound = Instant::now() + Duration::from_secs(12);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= bound {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("{name} timed out");
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(child.wait().unwrap().success(), "{name} failed");
    // libtest also exits successfully when --exact selected zero tests.
    assert!(marker.is_dir(), "{name} did not run");
    true
}

fn fixture() -> (tempfile::TempDir, Scratch) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        Command::new("sh")
            .args(["-c", "umask 077; exec git init -q"])
            .current_dir(&root)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .status()
            .unwrap()
            .success()
    );
    (tmp, Scratch::initialize(&root).unwrap())
}

fn ping(s: &Scratch, id: &str, lifecycle: Lifecycle) -> Ping {
    Ping {
        version: VERSION.into(),
        clone_id: s.clone_id().into(),
        incarnation: id.into(),
        lifecycle,
    }
}

fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(3)
}

#[test]
fn join_through_registration_while_predecessor_claim_is_live() {
    if ran_in_child() {
        return;
    }
    use Lifecycle::*;
    for stale in [false, true] {
        let (_dir, s) = fixture();
        let claim = File::open(s.launch_lock().unwrap()).unwrap();
        claim.try_lock().unwrap();
        let mut owner = Some(ServerGuard::acquire(&s).unwrap());
        let mut phases = [
            Some(("old", Stopping)),
            None,
            Some(("new", Starting)),
            Some(("new", Ready)),
        ]
        .into_iter();
        let ready = ensure(
            &s,
            &Launch::new(Path::new("/must-not-start")),
            deadline(),
            |_, _| match phases.next().unwrap() {
                None => {
                    drop(owner.take());
                    if stale {
                        Err(io::ErrorKind::ConnectionRefused.into())
                    } else {
                        Err(io::ErrorKind::NotFound.into())
                    }
                }
                Some((id, phase)) => {
                    if phase == Starting {
                        owner = Some(ServerGuard::acquire(&s).unwrap());
                    }
                    Ok(ping(&s, id, phase))
                }
            },
        )
        .unwrap();
        assert_eq!(ready.incarnation, "new");
        assert_eq!(ready.launched, None);
        assert!(phases.next().is_none());
        assert!(
            File::open(s.launch_lock().unwrap())
                .unwrap()
                .try_lock()
                .is_err()
        );
    }
}

#[test]
fn registration_between_observations_beats_the_absent_socket() {
    let (_dir, s) = fixture();
    let mut count = 0;
    let ready = ensure(
        &s,
        &Launch::new(Path::new("/must-not-start")),
        deadline(),
        |_, _| {
            count += 1;
            match count {
                1 => Err(io::ErrorKind::NotFound.into()),
                2 => Ok(ping(&s, "new", Lifecycle::Ready)),
                _ => panic!("did not join"),
            }
        },
    )
    .unwrap();
    assert_eq!(ready.incarnation, "new");
    assert!(ready.launched.is_none());
}

#[test]
fn starting_or_replacement_after_stopping_waits_for_ready_without_a_claim() {
    if ran_in_child() {
        return;
    }
    use Lifecycle::*;
    for first in [Starting, Stopping] {
        let (_dir, s) = fixture();
        let mut sequence = [
            (
                if first == Starting {
                    "successor"
                } else {
                    "old"
                },
                first,
            ),
            ("successor", Starting),
            ("successor", Ready),
        ]
        .into_iter();
        let ready = ensure(
            &s,
            &Launch::new(Path::new("/must-not-start")),
            deadline(),
            |_, _| {
                File::open(s.launch_lock()?)?.try_lock().unwrap();
                let (id, phase) = sequence.next().unwrap();
                Ok(ping(&s, id, phase))
            },
        )
        .unwrap();
        assert_eq!(ready.incarnation, "successor");
        assert!(ready.launched.is_none());
        assert!(sequence.next().is_none());
    }
}

#[test]
fn reject_wrong_identity_ambiguous_probes_and_late_readiness() {
    let (_dir, s) = fixture();
    let launch = Launch::new(Path::new("/must-not-start"));
    for bad in [
        ping(&s, "", Lifecycle::Ready),
        Ping {
            version: "old".into(),
            ..ping(&s, "id", Lifecycle::Starting)
        },
        Ping {
            clone_id: "other".into(),
            ..ping(&s, "id", Lifecycle::Ready)
        },
    ] {
        let error = ensure(&s, &launch, deadline(), |_, _| Ok(bad.clone())).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }
    for kind in [
        io::ErrorKind::TimedOut,
        io::ErrorKind::ConnectionReset,
        io::ErrorKind::WouldBlock,
    ] {
        let mut attempts = 0;
        let error = ensure(&s, &launch, deadline(), |_, _| {
            attempts += 1;
            Err(kind.into())
        })
        .unwrap_err();
        assert_eq!(error.kind(), kind);
        assert_eq!(attempts, 1);
    }
    let error = ensure(
        &s,
        &launch,
        Instant::now() + Duration::from_millis(10),
        |_, _| {
            std::thread::sleep(Duration::from_millis(12));
            Ok(ping(&s, "late", Lifecycle::Ready))
        },
    )
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
}

#[test]
fn held_lifetime_without_a_socket_blocks_start_and_releases_on_drop() {
    if ran_in_child() {
        return;
    }
    let (_dir, s) = fixture();
    let first = ServerGuard::acquire(&s).unwrap();
    let id = first.incarnation().to_owned();
    first.lifetime_file().try_lock().unwrap();
    assert_eq!(
        ServerGuard::acquire(&s).unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
    let error = ensure(
        &s,
        &Launch::new(Path::new("/must-not-start")),
        Instant::now() + Duration::from_millis(60),
        |_, _| Err(io::ErrorKind::ConnectionRefused.into()),
    )
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    drop(first);
    let next = ServerGuard::acquire(&s).unwrap();
    assert_ne!(id, next.incarnation());
}

#[path = "launch/process.rs"]
mod process;

#[path = "launch/race.rs"]
mod race;

#[test]
fn invalid_socket_mode_is_not_absence_even_during_bind() {
    let (_dir, s) = fixture();
    let _owner = ServerGuard::acquire(&s).unwrap();
    let socket = s.socket().unwrap();
    let _bound = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    fs::set_permissions(&socket, fs::Permissions::from_mode(0o700)).unwrap();
    let err = ensure(
        &s,
        &Launch::new(Path::new("/must-not-start")),
        deadline(),
        process::probe,
    )
    .unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    assert!(socket.exists());
    fs::set_permissions(&socket, fs::Permissions::from_mode(0o600)).unwrap();
    fs::remove_file(s.socket().unwrap()).unwrap();
}
