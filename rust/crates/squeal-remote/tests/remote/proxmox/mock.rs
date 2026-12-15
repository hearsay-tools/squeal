//! One fresh TLS connection per call. In proxy mode terminate the inner TLS
//! handshake ourselves, as an inspecting proxy would.
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use sha2::{Digest, Sha256};
use squeal_json::{Object, object};
use squeal_worktree::WorktreeEnv;
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

pub struct Mock {
    pub dir: tempfile::TempDir,
    pub pin: String,
    pub url: String,
    requests: Arc<Mutex<Vec<String>>>,
    pub connects: Arc<Mutex<Vec<String>>>,
    done: Arc<AtomicBool>,
    server: Option<JoinHandle<()>>,
}

fn receive(socket: &mut impl Read) -> String {
    let mut raw = Vec::new();
    let mut byte = [0];
    while raw.len() < 65536 && socket.read_exact(&mut byte).is_ok() {
        raw.push(byte[0]);
        if raw.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    let size = String::from_utf8_lossy(&raw)
        .lines()
        .find_map(|s| s.strip_prefix("Content-Length: "))
        .unwrap_or("0")
        .parse::<usize>()
        .unwrap();
    let _ = socket.take(size as u64).read_to_end(&mut raw);
    String::from_utf8(raw).unwrap()
}

impl Mock {
    pub fn new(handler: impl FnMut(&str) -> String + Send + 'static) -> Self {
        Self::start(false, handler)
    }
    pub fn start(proxy: bool, mut handler: impl FnMut(&str) -> String + Send + 'static) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let leaf = rcgen::generate_simple_self_signed(vec!["pve2".into()]).unwrap();
        let pin = Sha256::digest(leaf.cert.der())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        std::fs::write(dir.path().join("ca.pem"), leaf.cert.pem()).unwrap();
        #[allow(deprecated)]
        let tls = Arc::new(
            ServerConfig::builder()
                .with_no_client_auth()
                .with_single_cert(
                    vec![leaf.cert.der().clone()],
                    rustls::pki_types::PrivatePkcs8KeyDer::from(leaf.key_pair.serialize_der())
                        .into(),
                )
                .unwrap(),
        );
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!(
            "{}://{}",
            if proxy { "http" } else { "https" },
            listener.local_addr().unwrap()
        );
        let requests = Arc::new(Mutex::new(Vec::new()));
        let connects = Arc::new(Mutex::new(Vec::new()));
        let done = Arc::new(AtomicBool::new(false));
        let (seen, tunnels, stop) = (requests.clone(), connects.clone(), done.clone());
        let server = thread::spawn(move || {
            for sock in listener.incoming() {
                let mut sock = sock.unwrap();
                if stop.load(Ordering::Acquire) {
                    break;
                }
                sock.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                sock.set_write_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                if proxy {
                    tunnels.lock().unwrap().push(receive(&mut sock));
                    if sock.write_all(b"HTTP/1.1 200 OK\r\n\r\n").is_err() {
                        continue;
                    }
                }
                let mut conn = StreamOwned::new(ServerConnection::new(tls.clone()).unwrap(), sock);
                let request = receive(&mut conn);
                if request.is_empty() {
                    continue;
                }
                seen.lock().unwrap().push(request.clone());
                let response = handler(&request);
                let _ = conn.write_all(response.as_bytes());
                let _ = conn.flush();
            }
        });
        Self {
            dir,
            pin,
            url,
            requests,
            connects,
            done,
            server: Some(server),
        }
    }
    pub fn received(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
    pub fn reply(status: &str, body: &str) -> String {
        format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }
    pub fn ok(data: &str) -> String {
        Self::reply("200 OK", &format!(r#"{{"data":{data}}}"#))
    }
    pub fn config(&self) -> Object {
        object!{"apiUrl"=>&self.url,"tokenId"=>"test@pve!runner","pveNode"=>"pve2","template"=>900,"pool"=>"ci","tls"=>object!{"insecure"=>true},"bootstrap"=>"tree-sync"}.as_object().unwrap().clone()
    }
    pub fn env(&self) -> WorktreeEnv {
        self.vars(&[("PROXMOX_TOKEN_SECRET", "FAKEsecret")])
    }
    pub fn vars(&self, vars: &[(&str, &str)]) -> WorktreeEnv {
        let root = self.dir.path();
        WorktreeEnv::new(
            root.into(),
            root.into(),
            root.into(),
            "/usr/bin/git".into(),
            None,
            vars.iter()
                .map(|(k, v)| ((*k).into(), (*v).into()))
                .collect(),
        )
        .unwrap()
    }
}
impl Drop for Mock {
    fn drop(&mut self) {
        self.done.store(true, Ordering::Release);
        let _ = TcpStream::connect(self.url.split_once("://").unwrap().1);
        if self.server.take().unwrap().join().is_err() && !thread::panicking() {
            panic!("mock failed")
        }
    }
}
