use super::env;
use squeal_remote::providers::{
    http::{Request, exchange},
    proxy::*,
};
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
use url::Url;
#[test]
fn environment_precedence_and_no_proxy() {
    let e = env(&[
        ("https_proxy", "a:123"),
        ("HTTPS_PROXY", "b"),
        ("no_proxy", "*.lan, .example:123 [::1]:99"),
        ("NO_PROXY", "*"),
    ]);
    assert!(bypasses_proxy("api.LAN", 80, &e));
    assert!(bypasses_proxy("example", 123, &e));
    assert!(!bypasses_proxy("example", 124, &e));
    assert!(bypasses_proxy("::1", 99, &e));
    assert!(!bypasses_proxy("[::1]", 100, &e));
    let resolve = |host: &str, c| resolve_proxy(host, 443, &c, &e);
    assert!(
        resolve("host.lan", ProxyChoice::Environment)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        proxy_name(&resolve("h", ProxyChoice::Environment).unwrap().unwrap()),
        "a:123"
    );
    assert!(resolve("h", ProxyChoice::Direct).unwrap().is_none());
    assert!(
        resolve("host.lan", ProxyChoice::Literal("https://corp".into()))
            .unwrap()
            .is_some()
    );
    assert!(!clean_proxy_url("https://u:pw@corp"));
}
#[test]
fn proxy_variable_fails_closed() {
    for value in ["", "ftp://u:pwd@corp", "http://u:pwd@"] {
        let e = env(&[
            ("CORP_PROXY", value),
            ("HTTPS_PROXY", "a"),
            ("NO_PROXY", "*"),
        ]);
        let err = resolve_proxy(
            "example",
            443,
            &ProxyChoice::Variable("CORP_PROXY".into()),
            &e,
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("CORP_PROXY") && !err.contains("pwd"));
    }
}
fn serve(
    f: impl FnOnce(std::net::TcpStream, String) + Send + 'static,
) -> (u16, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    (
        port,
        thread::spawn(move || {
            let mut stream = listener.accept().unwrap().0;
            stream
                .set_read_timeout(Some(Duration::from_secs(4)))
                .unwrap();
            let mut bytes = Vec::new();
            while !bytes.ends_with(b"\r\n\r\n") {
                let mut b = [0];
                stream.read_exact(&mut b).unwrap();
                bytes.push(b[0]);
            }
            f(stream, String::from_utf8(bytes).unwrap())
        }),
    )
}
fn proxy(port: u16) -> Url {
    Url::parse(&format!("http://user:p%40ss@127.0.0.1:{port}")).unwrap()
}
#[test]
fn basic_connect_refusal_never_quotes_peer() {
    let (port, server) = serve(|mut s, msg| {
        assert!(msg.starts_with("CONNECT [::1]:99 HTTP/1.1"));
        assert!(msg.contains("Proxy-Authorization: Basic dXNlcjpwQHNz"));
        s.write_all(b"HTTP/1.1 407 secret\r\nX-Leak: secret\r\n\r\nsecret")
            .unwrap();
    });
    let err = connect_through(
        &proxy(port),
        "::1",
        99,
        &env(&[]),
        Duration::from_secs(3),
        None,
    )
    .err()
    .unwrap();
    assert_eq!(
        safe_reason(&err),
        format!("proxy 127.0.0.1:{port} refused CONNECT [::1]:99: 407")
    );
    server.join().unwrap();
}
#[test]
fn connect_deadline_and_abort_close_socket() {
    for abort in [false, true] {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let (port, server) = serve(move |mut s, _| {
            flag.store(abort, Ordering::Release);
            assert_eq!(s.read(&mut [0]).unwrap(), 0);
        });
        let err = connect_through(
            &proxy(port),
            "h",
            443,
            &env(&[]),
            Duration::from_millis(if abort { 5000 } else { 250 }),
            Some(&stop),
        )
        .err()
        .unwrap();
        assert!(safe_reason(&err).ends_with(if abort {
            "stopped"
        } else {
            "did not answer within 250 ms"
        }));
        server.join().unwrap();
    }
}
#[test]
fn plain_exchange_handles_content_length_and_rejects_oversize_or_bad_framing() {
    for (header, ok) in [
        ("Content-Length: 2", true),
        ("Content-Length: +2", false),
        ("Content-Length: 90000000", false),
        ("Content-Length: 2\r\nTransfer-Encoding: chunked", false),
    ] {
        let (port, server) =
            serve(move |mut s, _| write!(s, "HTTP/1.1 200 OK\r\n{header}\r\n\r\nok").unwrap());
        let response = exchange(
            Request::new("127.0.0.1", port, "GET", "/"),
            None,
            None,
            &env(&[]),
            Duration::from_secs(2),
            None,
        );
        assert_eq!(response.is_ok(), ok);
        server.join().unwrap();
    }
}

#[test]
fn plain_proxy_preserves_first_tunneled_bytes_without_sending_auth() {
    let (port, server) = serve(|mut s, msg| {
        assert_eq!(msg, "CONNECT host:443 HTTP/1.1\r\nHost: host:443\r\n\r\n");
        s.write_all(b"HTTP/1.1 200 OK\r\n\r\nready").unwrap();
    });
    let url = Url::parse(&format!("http://127.0.0.1:{port}")).unwrap();
    let mut s =
        connect_through(&url, "host", 443, &env(&[]), Duration::from_secs(3), None).unwrap();
    let mut b = [0; 5];
    s.read_exact(&mut b).unwrap();
    assert_eq!(&b, b"ready");
    server.join().unwrap();
}
#[test]
fn cancel_during_http_body_closes_even_when_peer_stays_open() {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let (port, server) = serve(move |mut s, _| {
        s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nreflected-secret")
            .unwrap();
        flag.store(true, Ordering::Release);
        assert_eq!(s.read(&mut [0]).unwrap(), 0);
    });
    let err = exchange(
        Request::new("127.0.0.1", port, "GET", "/"),
        None,
        None,
        &env(&[]),
        Duration::from_secs(10),
        Some(&stop),
    )
    .err()
    .unwrap();
    assert_eq!(safe_reason(&err), format!("127.0.0.1:{port}: stopped"));
    server.join().unwrap();
}
#[test]
fn config_checks_before_resolution_never_print_credentials() {
    let choice = |s| proxy_choice_of(squeal_json::parse(s).unwrap().as_object().unwrap());
    assert!(matches!(
        choice(r#"{"proxy":null,"proxyEnv":null}"#),
        Ok(ProxyChoice::Environment)
    ));
    assert!(matches!(
        choice(r#"{"proxy":false}"#),
        Ok(ProxyChoice::Direct)
    ));
    for input in [
        r#"{"proxyEnv":"http://secret"}"#,
        r#"{"proxy":"https://user:secret@host"}"#,
        r#"{"proxy":false,"proxyEnv":"ENV"}"#,
    ] {
        assert!(!choice(input).err().unwrap().to_string().contains("secret"));
    }
    let choice = choice(r#"{"proxyEnv":"CORP"}"#).unwrap();
    let e = env(&[("NO_PROXY", "*"), ("CORP", "https://user:secret@host")]);
    let p = resolve_proxy("target", 443, &choice, &e).unwrap().unwrap();
    assert_eq!(proxy_name(&p), "host:443");
    assert_eq!(
        safe_reason(&std::io::Error::other("secret")),
        "connection failed"
    );
}

#[test]
fn launcher_certificate_overrides_cannot_change_system_roots() {
    use sha2::{Digest, Sha256};
    use std::{fs, process::Command};
    const CHILD: &str = "SQUEAL_TEST_ROOT_SNAPSHOT";
    if let Some(output) = std::env::var_os(CHILD) {
        let system = trusted_roots(&env(&[]));
        #[cfg(target_os = "macos")]
        assert!(system.len() > webpki_roots::TLS_SERVER_ROOTS.len());
        let file = std::env::var("SQUEAL_TEST_REGISTERED_CA").unwrap();
        let registered = trusted_roots(&env(&[("SSL_CERT_FILE", &file)]));
        assert_eq!(registered.len(), system.len() + 1);
        assert!(registered.roots.starts_with(&system.roots));
        let mut keys: Vec<_> = registered
            .roots
            .iter()
            .map(|anchor| Sha256::digest(format!("{anchor:?}")).to_vec())
            .collect();
        keys.sort();
        fs::write(output, Sha256::digest(keys.concat())).unwrap();
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    let cert = |name: &str| {
        let path = scratch.path().join(name);
        let pair = rcgen::generate_simple_self_signed(vec![name.into()]).unwrap();
        fs::write(&path, pair.cert.pem()).unwrap();
        path
    };
    let registered = cert("registered.pem");
    let ambient = cert("ambient.pem");
    let snapshot = |key: &str, value: &str| {
        let output = tempfile::NamedTempFile::new_in(scratch.path()).unwrap();
        let mut cmd = Command::new(std::env::current_exe().unwrap());
        cmd.args([
            "--exact",
            "providers_core::proxy::launcher_certificate_overrides_cannot_change_system_roots",
        ])
        .env_remove("SSL_CERT_FILE")
        .env_remove("SSL_CERT_DIR")
        .env(CHILD, output.path())
        .env("SQUEAL_TEST_REGISTERED_CA", &registered);
        if !key.is_empty() {
            cmd.env(key, value);
        }
        let result = cmd.output().unwrap();
        assert!(result.status.success(), "{result:?}");
        let digest = fs::read(output.path()).unwrap();
        assert_eq!(digest.len(), 32);
        digest
    };
    let baseline = snapshot("", "");
    for key in ["SSL_CERT_FILE", "SSL_CERT_DIR"] {
        for value in ["", "/no/such/path"] {
            assert_eq!(snapshot(key, value), baseline, "{key}={value}");
        }
    }
    assert_eq!(
        snapshot("SSL_CERT_FILE", ambient.to_str().unwrap()),
        baseline
    );
}
