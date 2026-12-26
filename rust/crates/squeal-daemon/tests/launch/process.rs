use super::*;
use squeal_daemon::launch::Mode;
use std::env;
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::thread;

const LITERAL: &str = "--value= $$ $USER ${HOME} ' ; *";
const PAUSE: Duration = Duration::from_millis(5);

#[track_caller]
pub(super) fn until(done: impl FnMut() -> bool) {
    crate::poll::until(deadline(), 5, done);
}

pub(super) fn launch(root: &Path) -> Launch {
    // Only the test wrapper uses a shell: route the scratch root and literal
    // argument into libtest without changing the environment of this process.
    let mut launch = Launch::new(Path::new("/bin/sh"));
    launch.args = vec![
        "-c".into(),
        r#"umask 177; export SQUEAL_TEST_LAUNCH_FIXTURE="$1" LITERAL="$2"; exec "$3" --exact launch::process::server --nocapture"#.into(),
        "fixture".into(),
        root.into(),
        LITERAL.into(),
        env::current_exe().unwrap().into(),
    ];
    launch.bus_address = Some("unix:path=/no-such-squeal-test-bus".into());
    launch
}

// Stand-in for 65. In this disposable fixture a connection receives exactly
// one phase byte and the guard's 32-byte incarnation. No shutdown RPC.
pub(super) fn probe(s: &Scratch, end: Instant) -> io::Result<Ping> {
    let mut socket = UnixStream::connect(s.socket()?)?;
    socket.set_read_timeout(Some(end.saturating_duration_since(Instant::now())))?;
    let mut bytes = [0; 33];
    socket.read_exact(&mut bytes)?;
    let state = if bytes[0] == 1 {
        Lifecycle::Ready
    } else {
        Lifecycle::Starting
    };
    Ok(ping(s, std::str::from_utf8(&bytes[1..]).unwrap(), state))
}

#[test]
fn server() {
    let Some(root) = env::var_os("SQUEAL_TEST_LAUNCH_FIXTURE") else {
        return;
    };
    let root = Path::new(&root);
    let s = Scratch::open(root).unwrap();
    File::options()
        .create(true)
        .append(true)
        .open(root.join("starts"))
        .unwrap()
        .write_all(b"x")
        .unwrap();
    until(|| !root.join("before-adoption").exists());
    let guard = ServerGuard::inherit(&s).unwrap();
    assert_eq!(env::var("LITERAL").unwrap(), LITERAL);
    assert_eq!(
        rustix::process::getsid(None).unwrap(),
        rustix::process::getpid()
    );
    let flags = rustix::io::fcntl_getfd(guard.lifetime_file()).unwrap();
    assert!(flags.contains(rustix::io::FdFlags::CLOEXEC));
    #[cfg(target_os = "linux")]
    {
        for fd in 0..3 {
            assert_eq!(
                fs::read_link(format!("/proc/self/fd/{fd}")).unwrap(),
                Path::new("/dev/null")
            );
        }
        fs::write(root.join("group"), fs::read("/proc/self/cgroup").unwrap()).unwrap();
    }
    fs::write(root.join("server-pid"), std::process::id().to_string()).unwrap();
    let socket = s.socket().unwrap();
    if socket.exists() {
        assert_eq!(
            UnixStream::connect(&socket).unwrap_err().kind(),
            io::ErrorKind::ConnectionRefused
        );
        fs::remove_file(&socket).unwrap();
    }
    // One writer of this scratch address. No live daemon or shared server.
    let listener = UnixListener::bind(s.socket().unwrap()).unwrap();
    fs::set_permissions(&socket, fs::Permissions::from_mode(0o600)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let end = Instant::now() + Duration::from_secs(8);
    while Instant::now() < end && root.exists() {
        if root.join(guard.incarnation()).exists() {
            // No destructors or socket cleanup.
            std::process::exit(19);
        }
        match listener.accept() {
            Ok((mut client, _)) => {
                let gate = root.join("hold-reply");
                if gate.exists() {
                    fs::write(root.join("accepted"), []).unwrap();
                    until(|| !gate.exists());
                }
                let mut bytes = vec![u8::from(root.join("registered").exists())];
                bytes.extend(guard.incarnation().bytes());
                // A probe that reached its deadline no longer wants the reply.
                if let Err(e) = client.write_all(&bytes)
                    && !matches!(
                        e.kind(),
                        io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset
                    )
                {
                    panic!("fixture reply failed: {e}");
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => thread::sleep(PAUSE),
            Err(e) => panic!("{e}"),
        }
        if root.join("finish").exists() {
            break;
        }
    }
    fs::remove_file(&socket).unwrap();
}

pub(super) fn assert_reaped(root: &Path) {
    if cfg!(target_os = "linux") {
        let pid = fs::read_to_string(root.join("server-pid")).unwrap();
        until(|| !Path::new("/proc").join(&pid).exists());
    }
}

pub(super) fn finish(root: &Path, s: &Scratch) {
    fs::write(root.join("finish"), []).unwrap();
    until(|| ServerGuard::acquire(s).is_ok());
    assert_reaped(root);
    assert!(!s.socket().unwrap().exists());
    File::open(s.launch_lock().unwrap())
        .unwrap()
        .try_lock()
        .unwrap();
}

#[test]
fn real_setsid_launch_has_one_claim_until_ready_and_no_lock_leak() {
    if launch_isolated() {
        return;
    }
    let (dir, s) = fixture();
    let root = dir.path().canonicalize().unwrap();
    let mut starting = None;
    let result = ensure(&s, &launch(&root), deadline(), |s, d| {
        let reply = probe(s, d)?;
        // The claim must still be held when the Ready reply arrives.
        assert!(matches!(
            File::open(s.launch_lock()?)?.try_lock(),
            Err(std::fs::TryLockError::WouldBlock)
        ));
        if reply.lifecycle == Lifecycle::Starting {
            starting = Some(reply.incarnation.clone());
            fs::write(root.join("registered"), [])?;
        }
        Ok(reply)
    })
    .unwrap();
    File::open(s.launch_lock().unwrap())
        .unwrap()
        .try_lock()
        .unwrap();
    assert_eq!(
        ServerGuard::acquire(&s).unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
    assert_eq!(result.launched, Some(Mode::Setsid));
    assert_eq!(starting.unwrap(), result.incarnation);
    let live = probe(&s, deadline()).unwrap();
    assert_eq!(live.lifecycle, Lifecycle::Ready);
    assert_eq!(live.incarnation, result.incarnation);
    assert_eq!(fs::read(root.join("starts")).unwrap(), b"x");
    #[cfg(target_os = "linux")]
    assert_eq!(
        fs::read(root.join("group")).unwrap(),
        fs::read("/proc/self/cgroup").unwrap()
    );
    finish(&root, &s);
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires a working user systemd bus"]
fn real_scope_runs_in_its_own_cgroup_and_does_not_retry_a_failed_server() {
    if launch_isolated() {
        return;
    }
    let (dir, s) = fixture();
    let root = dir.path().canonicalize().unwrap();
    let mut launch = launch(&root);
    launch.runtime_dir = env::var_os("XDG_RUNTIME_DIR");
    launch.bus_address = env::var_os("DBUS_SESSION_BUS_ADDRESS");
    fs::write(root.join("registered"), []).unwrap();
    let result = ensure(&s, &launch, deadline(), probe).unwrap();
    assert_eq!(result.launched, Some(Mode::Scope));
    let group = fs::read_to_string(root.join("group")).unwrap();
    assert_ne!(group, fs::read_to_string("/proc/self/cgroup").unwrap());
    assert!(group.trim_end().ends_with(".scope"), "{group}");
    eprintln!("scope verified: {group}");
    // One test process that the kernel ends must not take the daemon with it.
    let unit = group.trim_end().rsplit('/').next().unwrap();
    let mut show = std::process::Command::new("/usr/bin/systemctl");
    show.args(["--user", "show", "-p", "OOMPolicy", unit]);
    let policy = String::from_utf8(show.output().unwrap().stdout).unwrap();
    // An old systemd has no such rule for a scope and prints nothing.
    assert!(
        matches!(policy.trim(), "OOMPolicy=continue" | ""),
        "{policy}"
    );
    finish(&root, &s);
    launch.args = vec![
        "-c".into(),
        r#"printf x >> "$1/starts"; exit 1"#.into(),
        "fixture".into(),
        root.as_os_str().into(),
    ];
    let err = ensure(&s, &launch, deadline(), probe).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::Other);
    assert_eq!(fs::read(root.join("starts")).unwrap(), b"xx");
}

#[test]
fn timeout_does_not_free_the_childs_lifetime_or_launch_again() {
    if launch_isolated() {
        return;
    }
    let (dir, s) = fixture();
    let root = dir.path().canonicalize().unwrap();
    let launch = launch(&root);
    // Force the deadline-limited probe to close before its reply, then
    // require the same server to answer the next connection.
    let gate = root.join("hold-reply");
    fs::write(&gate, []).unwrap();
    let err = ensure(
        &s,
        &launch,
        Instant::now() + Duration::from_millis(500),
        probe,
    )
    .unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::TimedOut);
    assert!(ServerGuard::acquire(&s).is_err());
    assert!(root.join("accepted").exists());
    fs::remove_file(gate).unwrap();
    let starting = probe(&s, deadline()).unwrap();
    assert_eq!(starting.lifecycle, Lifecycle::Starting);
    fs::write(root.join("registered"), []).unwrap();
    let ready = ensure(&s, &launch, deadline(), probe).unwrap();
    assert_eq!(ready.incarnation, starting.incarnation);
    assert!(ready.launched.is_none());
    assert_eq!(fs::read(root.join("starts")).unwrap(), b"x");
    finish(&root, &s);
}
