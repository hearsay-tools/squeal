//! Keep the blocked stderr and the retained witness in a different process
//! from the launcher. Only the launcher may fork while that offer is pending.
use super::*;
use rustix::fs::{OFlags, fcntl_setfl};
use squeal_daemon::{
    launch::{self, Launch},
    socket::{self, Request},
};
use std::{
    env,
    io::{self, Read},
    process::{Child, Stdio},
};

const ROOT: &str = "SQUEAL_TEST_PRIVATE_ROOT";
const SIZE: usize = 1024 * 1024;

#[test]
fn child() {
    let Some(path) = env::var_os(ROOT) else {
        return;
    };
    let root = Path::new(&path);
    let scratch = Scratch::open(root).unwrap();
    if env::var_os("INHERIT").is_some() {
        let _guard = ServerGuard::inherit(&scratch).unwrap();
        assert!(
            !scratch
                .socket()
                .unwrap()
                .with_extension("suspended")
                .exists()
        );
        std::process::exit(19);
    }
    let id = layout::worktree_id_of_real_path(root.to_str().unwrap());
    let key = Key::new(&id, "s", "main").unwrap();
    let c = snapshot(&scratch, StoreKind::Main, |tx| key.resolve(tx))
        .unwrap()
        .unwrap();
    let by = end();
    let (active, pin, report) = offer(&scratch, root, &c, by);
    let suspended = active.suspend(pin, report.clone()).unwrap();
    io::stderr().write_all(&vec![b'x'; SIZE]).unwrap();
    let result = suspended.verdict(&report, true, 3, by, |_, _, _, _| unreachable!());
    assert!(
        matches!(result, Err(squeal_daemon::receipts::PrivateError::Io(e))
        if e.kind() == io::ErrorKind::NotFound)
    );
    assert!(Instant::now() < by, "expiry could mask a stale vote");
    std::process::exit(17);
}

fn command(f: &Fixture) -> Command {
    let mut cmd = Command::new(env::current_exe().unwrap());
    cmd.env_clear()
        .env(ROOT, &f.root)
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .args([
            "--exact",
            "suspension::private::process::child",
            "--nocapture",
        ])
        .stdout(Stdio::null());
    cmd
}

/// A hook and the line of its log that is not read to its end yet.
struct Blocked(Child, Vec<u8>);
impl Drop for Blocked {
    fn drop(&mut self) {
        if self.0.try_wait().unwrap().is_none() {
            self.0.kill().unwrap();
            self.0.wait().unwrap();
        }
    }
}
impl Blocked {
    fn start(f: &Fixture) -> Self {
        let mut b = Self(command(f).stderr(Stdio::piped()).spawn().unwrap(), vec![]);
        fcntl_setfl(b.0.stderr.as_ref().unwrap(), OFlags::NONBLOCK).unwrap();
        b.read(1);
        assert!(b.0.try_wait().unwrap().is_none());
        assert!(
            f.scratch
                .socket()
                .unwrap()
                .with_extension("suspended")
                .exists()
        );
        b
    }
    fn read(&mut self, mut left: usize) {
        let by = end();
        let mut buf = [0; 8192];
        while left > 0 {
            assert!(Instant::now() < by);
            let n = left.min(buf.len());
            match self.0.stderr.as_mut().unwrap().read(&mut buf[..n]) {
                Ok(0) => panic!("lost output"),
                Ok(n) => {
                    for &byte in &buf[..n] {
                        // What a slow disk writes to the log is a line of its own.
                        if self.1.is_empty() && byte == b'x' {
                            left -= 1;
                            continue;
                        }
                        self.1.push(byte);
                        if byte == b'\n' {
                            assert_eq!(crate::said::said(&self.1), "");
                            self.1.clear();
                        }
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(1))
                }
                Err(e) => panic!("{e}"),
            }
        }
    }
}

pub(super) fn lifetime(scratch: &Scratch) -> fs::File {
    fs::OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(scratch.lifetime_lock().unwrap())
        .unwrap()
}

#[test]
fn crash_during_output_leaves_only_a_revocable_witness() {
    let f = Fixture::new();
    let c = f.register("main");
    drop(Blocked::start(&f)); // SIGKILL, no destructor
    assert!(f.owed(&c));
    let lock = lifetime(&f.scratch);
    lock.try_lock().unwrap();
    let status = command(&f)
        .env("INHERIT", "1")
        .stdin(lock)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(19));
    drop(ServerGuard::acquire(&f.scratch).unwrap());
    assert!(f.owed(&c));
}

#[test]
fn a_linked_peer_launches_and_retires_while_stderr_is_full() {
    let f = Fixture::new();
    let dir = tempfile::tempdir().unwrap();
    let peer = dir.path().canonicalize().unwrap().join("linked");
    assert!(
        Command::new("sh")
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .current_dir(&f.root)
            .args([
                "-ec",
                r#"umask 077
        git -c user.name=test -c user.email=test@example.invalid commit --allow-empty -qm init
        exec git worktree add -q --detach "$1""#,
                "fixture"
            ])
            .arg(&peer)
            .status()
            .unwrap()
            .success()
    );
    let scratch = Scratch::open(&peer).unwrap();
    let c = f.register("main");
    let mut blocked = Blocked::start(&f);
    let mut launch = Launch::new(Path::new(env!("CARGO_BIN_EXE_squeal-dev")));
    launch.args = vec!["serve-inherited".into(), peer.into()];
    launch.bus_address = Some("unix:path=/no-such-squeal-test-bus".into());
    let by = Instant::now() + Duration::from_secs(2);
    let ready = launch::ensure(&scratch, &launch, by, socket::ping).unwrap();
    let hello = socket::ping(&scratch, by).unwrap();
    socket::call(&scratch, &hello, &Request::Shutdown, by)
        .unwrap()
        .unwrap();
    assert_eq!(ready.incarnation, hello.incarnation);
    assert!(ready.launched.is_some());
    loop {
        let lock = lifetime(&scratch);
        if lock.try_lock().is_ok() {
            break;
        }
        assert!(Instant::now() < by);
        thread::sleep(Duration::from_millis(5));
    }
    assert!(!scratch.socket().unwrap().exists());
    assert!(
        !scratch
            .socket()
            .unwrap()
            .with_extension("suspended")
            .exists()
    );
    assert!(blocked.0.try_wait().unwrap().is_none());
    blocked.read(SIZE - 1);
    let by = end();
    while blocked.0.try_wait().unwrap().is_none() {
        assert!(Instant::now() < by);
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(blocked.0.wait().unwrap().code(), Some(17));
    assert!(f.owed(&c));
}
