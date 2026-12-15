mod pools;

use std::{
    io::ErrorKind,
    net::{TcpListener, TcpStream},
    process::{Child, Command},
    time::{Duration, Instant},
};

// A command that exits before opening a tunnel must fail the test, not
// leave the test process waiting for a connection that will never come.
fn accept(listener: &TcpListener, child: &mut Child) -> TcpStream {
    listener.set_nonblocking(true).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match listener.accept() {
            Ok((socket, _)) => {
                socket.set_nonblocking(false).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(10)))
                    .unwrap();
                return socket;
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                assert_eq!(
                    child.try_wait().unwrap(),
                    None,
                    "tunnel ended before connect"
                );
                assert!(Instant::now() < deadline, "no tunnel connection");
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(e) => panic!("loopback accept: {e}"),
        }
    }
}

#[test]
fn tunnel_rejects_bad_flags_without_reflecting_secrets() {
    let scratch = tempfile::tempdir().unwrap();
    for args in [
        vec!["--proxy", "https://user:secret@example.com"],
        vec!["--proxy-env", "SECRET", "--no-proxy"],
        vec!["--api-key-env", "secret!"],
        vec!["--port", "65536"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_squeal"))
            .env_clear()
            .current_dir(scratch.path())
            .env("HOME", scratch.path())
            .args(["remote-tunnel", "agent37", "machine-1"])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(error.starts_with("usage: squeal remote-tunnel "), "{error}");
        assert!(!error.contains("secret"));
    }
}

#[test]
fn missing_key_or_proxy_fails_before_network() {
    let scratch = tempfile::tempdir().unwrap();
    for (flag, name) in [("--proxy-env", "PROXY"), ("--api-key-env", "MISSING_KEY")] {
        let output = Command::new(env!("CARGO_BIN_EXE_squeal"))
            .env_clear()
            .current_dir(scratch.path())
            .env("HOME", scratch.path())
            .args(["remote-tunnel", "agent37", "machine-1", flag, name])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(255));
        assert!(output.stdout.is_empty());
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(
            error.starts_with("squeal remote-tunnel: ") && error.contains(name),
            "{error}"
        );
    }
}

#[test]
fn proxy_refusal_with_open_stdin_never_prints_the_response_or_credentials() {
    use std::{
        io::{BufRead, BufReader, Write},
        process::Stdio,
    };
    let scratch = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut child = Command::new(env!("CARGO_BIN_EXE_squeal"))
        .env_clear()
        .current_dir(scratch.path())
        .env("HOME", scratch.path())
        .env("PROXY", format!("http://user:secret@127.0.0.1:{port}"))
        .args([
            "remote-tunnel",
            "agent37",
            "machine-1",
            "--proxy-env",
            "PROXY",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _stdin = child.stdin.take().unwrap();
    let mut stream = accept(&listener, &mut child);
    let mut head = BufReader::new(&stream).lines().map(Result::unwrap);
    assert!(
        head.next()
            .unwrap()
            .starts_with("CONNECT machine-1-22022.agent37.app:443 ")
    );
    assert!(head.any(|line| line.is_empty()));
    stream
        .write_all(b"HTTP/1.1 403 secret\r\nAuthorization: Basic secret\r\n\r\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(255));
    assert!(output.stdout.is_empty());
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(
        error.contains("403") && !error.contains("secret") && !error.contains("Authorization"),
        "{error}"
    );
}

#[test]
fn eof_during_open_exits_cleanly_and_restores_both_descriptors() {
    use std::{
        os::{fd::OwnedFd, unix::net::UnixStream},
        process::Stdio,
    };
    #[allow(unsafe_code)]
    fn flags(stream: &UnixStream) -> i32 {
        use std::os::fd::AsRawFd;
        // SAFETY: stream owns fd for this read-only F_GETFL call.
        let result = unsafe { libc::fcntl(stream.as_raw_fd(), libc::F_GETFL) };
        assert!(result >= 0);
        result
    }
    let scratch = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let (input, writer) = UnixStream::pair().unwrap();
    let (output, _reader) = UnixStream::pair().unwrap();
    let original = (flags(&input), flags(&output));
    let mut child = Command::new(env!("CARGO_BIN_EXE_squeal"))
        .env_clear()
        .current_dir(scratch.path())
        .env("HOME", scratch.path())
        .env("KEY", "test-key")
        .args([
            "remote-tunnel",
            "agent37",
            "machine-1",
            "--no-proxy",
            "--api-key-env",
            "KEY",
            "--host",
            "127.0.0.1",
            "--port",
            &listener.local_addr().unwrap().port().to_string(),
        ])
        .stdin(OwnedFd::from(input.try_clone().unwrap()))
        .stdout(OwnedFd::from(output.try_clone().unwrap()))
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _peer = accept(&listener, &mut child);
    let active = (flags(&input), flags(&output));
    drop(writer);
    let result = child.wait_with_output().unwrap();
    assert_eq!(result.status.code(), Some(0));
    assert!(result.stderr.is_empty());
    assert_eq!(
        active,
        (original.0 | libc::O_NONBLOCK, original.1 | libc::O_NONBLOCK)
    );
    assert_eq!((flags(&input), flags(&output)), original);
}
