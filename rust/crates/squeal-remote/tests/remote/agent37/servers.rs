use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

pub fn serve<T: Send + 'static>(
    f: impl FnOnce(TcpStream) -> T + Send + 'static,
) -> (u16, JoinHandle<T>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    (port, thread::spawn(move || f(accept(&listener))))
}
pub fn accept(listener: &TcpListener) -> TcpStream {
    listener.set_nonblocking(true).unwrap();
    let start = Instant::now();
    let limit = Duration::from_secs(10);
    loop {
        match listener.accept() {
            Ok((socket, _)) => {
                socket.set_nonblocking(false).unwrap();
                socket.set_read_timeout(Some(limit)).unwrap();
                socket.set_write_timeout(Some(limit)).unwrap();
                return socket;
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && start.elapsed() < limit => {
                thread::sleep(Duration::from_millis(2))
            }
            Err(e) => panic!("mock accept: {e}"),
        }
    }
}
pub fn head(s: &mut impl Read) -> String {
    let mut h = Vec::new();
    while !h.ends_with(b"\r\n\r\n") {
        let mut b = [0];
        s.read_exact(&mut b).unwrap();
        h.push(b[0]);
        assert!(h.len() < 65536);
    }
    String::from_utf8(h).unwrap()
}
pub fn answer(s: &mut (impl Read + Write), status: u16, body: &str) -> String {
    let h = head(s);
    let n = h
        .lines()
        .find_map(|l| l.strip_prefix("Content-Length: "))
        .map_or(0, |v| v.parse().unwrap());
    let mut b = vec![0; n];
    s.read_exact(&mut b).unwrap();
    write!(s,"HTTP/1.1 {status} reflected-secret\r\nX-Header: peer-secret\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
    s.flush().unwrap();
    h + &String::from_utf8(b).unwrap()
}
pub fn api(steps: Vec<(u16, &'static str)>) -> (String, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/prefix///", listener.local_addr().unwrap());
    (
        url,
        thread::spawn(move || {
            steps
                .into_iter()
                .map(|(status, body)| answer(&mut accept(&listener), status, body))
                .collect()
        }),
    )
}
#[derive(Clone)]
pub struct Tls(std::sync::Arc<rustls::ServerConfig>);
impl Tls {
    #[allow(deprecated)] // Explicit ring provider, matching the client.
    pub fn new(path: &std::path::Path) -> Self {
        let pair = rcgen::generate_simple_self_signed(vec!["localhost".into(), "127.0.0.1".into()])
            .unwrap();
        std::fs::write(path, pair.cert.pem()).unwrap();
        let cfg = rustls::ServerConfig::builder_with_provider(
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
        Self(cfg.into())
    }
    pub fn wrap<S: Read + Write>(&self, s: S) -> rustls::StreamOwned<rustls::ServerConnection, S> {
        rustls::StreamOwned::new(rustls::ServerConnection::new(self.0.clone()).unwrap(), s)
    }
}
pub fn connect(s: &mut (impl Read + Write)) -> String {
    let h = head(s);
    s.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap();
    s.flush().unwrap();
    h
}
