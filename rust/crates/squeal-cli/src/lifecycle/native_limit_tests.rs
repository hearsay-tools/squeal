//! 032-1072: a request that the daemon closed at its limit, beside a daemon
//! that left. A stand-in closes each connection without an answer.
use super::*;
use std::{
    io::{Read, Write},
    os::unix::{fs::PermissionsExt, net::UnixListener},
    process::Command,
};

/// What a start hears if the connection ends `early` before its own limit.
fn closed(limit: Duration, early: Duration) -> Box<dyn std::error::Error> {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    let git = Command::new("/bin/sh")
        .args(["-c", "umask 077; exec git init -q"])
        .current_dir(&root)
        .status();
    assert!(git.unwrap().success());
    let s = Scratch::initialize(&root).unwrap();
    let owner = Pong {
        version: squeal_daemon::VERSION.into(),
        clone_id: s.clone_id().into(),
        incarnation: "a".repeat(32),
        lifecycle: Lifecycle::Ready,
    };
    let path = s.socket().unwrap();
    let listener = UnixListener::bind(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let hello = format!(
        r#"[1,"{}","{}","{}","ready"]"#,
        owner.version, owner.clone_id, owner.incarnation
    );
    let end = Instant::now() + limit;
    thread::scope(|scope| {
        scope.spawn(move || {
            let mut stream = listener.accept().unwrap().0;
            stream
                .write_all(&(hello.len() as u32).to_be_bytes())
                .unwrap();
            stream.write_all(hello.as_bytes()).unwrap();
            let mut len = [0; 4];
            stream.read_exact(&mut len).unwrap();
            let mut request = vec![0; u32::from_be_bytes(len) as usize];
            stream.read_exact(&mut request).unwrap();
            thread::sleep((end - early).saturating_duration_since(Instant::now()));
        });
        ask(&s, &owner, &Request::Stats, end).unwrap_err()
    })
}

/// The start then looks whether the copy of the stable release's results moves.
#[test]
fn a_call_that_ends_at_the_limit_timed_out() {
    let e = closed(Duration::from_millis(300), Duration::from_millis(1));
    assert!(timed_out(e.as_ref()), "{e:?}");
}

#[test]
fn a_call_that_ends_before_the_limit_is_told_as_a_daemon_that_left() {
    let limit = Duration::from_secs(20);
    let e = closed(limit, limit);
    assert!(e.is::<Left>(), "{e:?}");
}
