use super::env;
use sha2::{Digest, Sha256};
use squeal_remote::providers::{
    http::{self, Request, Trust},
    proxy::{LocalError, ProxyChoice, trusted_roots},
};
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::Arc,
    thread,
    time::Duration,
};
const WAIT: Duration = Duration::from_secs(5);
struct Server {
    pem: String,
    pin: String,
    config: Arc<rustls::ServerConfig>,
}
impl Server {
    #[allow(deprecated)] // Explicit ring provider, as in the client.
    fn new(name: &str) -> Self {
        let pair = rcgen::generate_simple_self_signed(vec![name.into()]).unwrap();
        let config = rustls::ServerConfig::builder_with_provider(
            rustls::crypto::ring::default_provider().into(),
        )
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![pair.cert.der().clone()],
            rustls::pki_types::PrivatePkcs8KeyDer::from(pair.key_pair.serialize_der()).into(),
        )
        .unwrap();
        Self {
            pem: pair.cert.pem(),
            pin: Sha256::digest(pair.cert.der())
                .iter()
                .map(|b| format!("{b:02X}"))
                .collect::<Vec<_>>()
                .join(":"),
            config: config.into(),
        }
    }
    fn serve(&self, proxy: bool) -> (u16, thread::JoinHandle<Option<String>>) {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let config = self.config.clone();
        (
            port,
            thread::spawn(move || {
                let socket = server.accept().unwrap().0;
                socket.set_read_timeout(Some(WAIT)).unwrap();
                let mut socket: Box<dyn Duplex> = Box::new(socket);
                if proxy {
                    let mut outer = rustls::StreamOwned::new(
                        rustls::ServerConnection::new(config.clone()).unwrap(),
                        socket,
                    );
                    assert!(headers(&mut outer)?.starts_with("CONNECT localhost:443 HTTP/1.1"));
                    assert_eq!(outer.conn.server_name(), Some("localhost"));
                    outer.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap();
                    socket = Box::new(outer);
                }
                let mut stream = rustls::StreamOwned::new(
                    rustls::ServerConnection::new(config).unwrap(),
                    socket,
                );
                let request = headers(&mut stream)?;
                assert!(request.contains("Authorization: Bearer secret"));
                stream.write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nok\r\n0\r\n\r\n").unwrap();
                Some(stream.conn.server_name().unwrap_or_default().into())
            }),
        )
    }
}
trait Duplex: Read + Write {}
impl<T: Read + Write> Duplex for T {}
fn headers(stream: &mut impl Read) -> Option<String> {
    let mut data = Vec::new();
    while !data.ends_with(b"\r\n\r\n") {
        let mut b = [0];
        if stream.read_exact(&mut b).is_err() {
            assert!(data.is_empty());
            return None;
        }
        data.push(b[0]);
    }
    Some(String::from_utf8(data).unwrap())
}
fn call(
    server: &Server,
    trust: &Trust,
    vars: &[(&str, &str)],
    proxy: bool,
) -> Result<String, LocalError> {
    let (port, join) = server.serve(proxy);
    let (host, dest, choice) = if proxy {
        (
            "localhost",
            443,
            ProxyChoice::Literal(format!("https://localhost:{port}")),
        )
    } else {
        ("127.0.0.1", port, ProxyChoice::Direct)
    };
    let mut request = Request::new(host, dest, "GET", "/");
    request.headers.push(("Authorization", "Bearer secret"));
    let result = http::request(request, trust, &choice, &env(vars), WAIT, None);
    let sni = join.join().unwrap();
    if result.is_err() {
        assert!(sni.is_none());
    }
    let response = result?;
    assert_eq!(response.body, b"ok");
    Ok(sni.unwrap())
}
#[test]
fn bad_pin_sends_no_http() {
    let s = Server::new("localhost");
    let expected = ["00"; 32].join(":");
    let pin = Trust::Fingerprint {
        sha256_colon_hex: expected.clone(),
    };
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.write_all(s.pem.as_bytes()).unwrap();
    let vars = [("SSL_CERT_FILE", file.path().to_str().unwrap())];
    for proxy in [false, true] {
        assert_eq!(
            call(&s, &pin, &vars, proxy),
            Err(LocalError::FingerprintMismatch {
                expected: expected.clone(),
                actual: s.pin.clone()
            })
        );
        let good = Trust::Fingerprint {
            sha256_colon_hex: s.pin.clone(),
        };
        assert_eq!(
            call(&s, &good, &vars, proxy).unwrap(),
            if proxy { "localhost" } else { "" }
        );
    }
    assert!(
        call(&s, &Trust::System, &[], true)
            .unwrap_err()
            .to_string()
            .contains("untrusted certificate")
    );
}
#[test]
fn ca_override_verifies_the_named_host_and_ip_omits_sni() {
    let s = Server::new("private-subject");
    let named = |server_name| Trust::Ca {
        pem: s.pem.clone(),
        server_name,
    };
    let error = call(&s, &named(None), &[], false).unwrap_err().to_string();
    assert!(error.contains("untrusted certificate") && !error.contains("private-subject"));
    assert_eq!(
        call(&s, &named(Some("private-subject".into())), &[], false).unwrap(),
        "private-subject"
    );
    assert_eq!(call(&s, &Trust::Insecure, &[], false).unwrap(), "");
}
#[test]
fn same_size_same_mtime_ca_rotation_replaces_trust() {
    let a = Server::new("127.0.0.1");
    let b = Server::new("127.0.0.1");
    for key in ["NODE_EXTRA_CA_CERTS", "SSL_CERT_FILE"] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bundle");
        let vars = [(key, path.to_str().unwrap())];
        let e = env(&vars);
        assert!(Arc::ptr_eq(&trusted_roots(&e), &trusted_roots(&env(&[]))));
        let write = |s: &Server| {
            let mut file = std::fs::File::create(&path).unwrap();
            write!(file, "{:<2048}", s.pem).unwrap();
            file.set_modified(std::time::UNIX_EPOCH + Duration::from_secs(1000))
                .unwrap();
        };
        write(&a);
        let old = trusted_roots(&e);
        assert!(Arc::ptr_eq(&old, &trusted_roots(&e)));
        assert_eq!(call(&a, &Trust::System, &vars, false).unwrap(), "");
        write(&b);
        assert!(!Arc::ptr_eq(&old, &trusted_roots(&e)));
        assert!(call(&a, &Trust::System, &vars, false).is_err());
        assert_eq!(call(&b, &Trust::System, &vars, false).unwrap(), "");
    }
}
#[test]
fn abort_closes_a_stalled_handshake() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let server = thread::spawn(move || {
        let mut s = listener.accept().unwrap().0;
        s.set_read_timeout(Some(WAIT)).unwrap();
        let mut hello = [0; 1];
        s.read_exact(&mut hello).unwrap();
        assert_eq!(hello, [22]);
        flag.store(true, Ordering::Release);
        let mut rest = Vec::new();
        s.read_to_end(&mut rest).unwrap();
    });
    let err = http::open_endpoint(
        "127.0.0.1",
        port,
        Some(&Trust::Insecure),
        None,
        &env(&[]),
        WAIT,
        Some(&stop),
    )
    .err()
    .unwrap();
    assert_eq!(err.to_string(), format!("127.0.0.1:{port}: stopped"));
    server.join().unwrap();
}
