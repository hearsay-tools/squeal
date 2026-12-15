use std::process::Command;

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
        io::{Read, Write},
        net::TcpListener,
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
    let (mut stream, _) = listener.accept().unwrap();
    let mut data = [0; 1024];
    let n = stream.read(&mut data).unwrap();
    assert!(data[..n].starts_with(b"CONNECT machine-1-22022.agent37.app:443 "));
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
mod pools;
