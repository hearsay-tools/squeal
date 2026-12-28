//! One SSH connection per tunnel. The CLI can also supply nonblocking
//! stdin/stdout directly, without opening a listening port.
use super::{
    API_KEY_ENV,
    net::api_key,
    websocket::{upgrade_answer, upgrade_request},
};
use crate::{
    provider::{MachineResult, RemoteTunnel, SshTarget},
    providers::{
        config::owned_env,
        http::{Deadline, Stream, Trust, authority, open_endpoint},
        proxy::{LocalError, ProxyChoice, local, resolve_proxy},
    },
};
use squeal_worktree::WorktreeEnv;
use std::{
    io::{self, Read, Write},
    net::{SocketAddr, TcpListener},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use url::Url;
mod bridge;

pub const TUNNEL_FAILED: u8 = 255;
const TICK: Duration = Duration::from_millis(2);
/// Between two upgrades while the gateway does not reach the machine yet.
const PAUSE: Duration = Duration::from_millis(500);
/// All proxy/key variables refer to the supplied registration, never process env.
pub struct TunnelOptions {
    pub host: String,
    pub port: u16,
    pub key_env: String,
    pub proxy: ProxyChoice,
    pub connect_timeout: Duration,
    pub close_timeout: Duration,
    pub ssh_user: String,
    pub ssh_key_path: Option<String>,
}
impl TunnelOptions {
    pub fn new(host: impl Into<String>) -> Self {
        Self {
            host: host.into(),
            port: 443,
            key_env: API_KEY_ENV.into(),
            proxy: ProxyChoice::Environment,
            connect_timeout: Duration::from_secs(30),
            close_timeout: Duration::from_secs(5),
            ssh_user: "node".into(),
            ssh_key_path: None,
        }
    }
    fn route(&self, env: &WorktreeEnv) -> Result<Option<Url>, LocalError> {
        let what = authority(&self.host, self.port)?;
        let route = resolve_proxy(&self.host, self.port, &self.proxy, env).and_then(|route| {
            api_key(&self.key_env, route.is_some(), env)?;
            Ok(route)
        });
        route.map_err(|e| local(format!("tunnel to {what}: {e}")))
    }
}

type Outcome = Result<Option<String>, LocalError>;
pub struct Agent37Tunnel {
    target: SshTarget,
    addr: SocketAddr,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<Outcome>>,
}
impl Agent37Tunnel {
    pub fn local_addr(&self) -> SocketAddr {
        self.addr
    }
    /// A peer close or drop after opening is a diagnostic, not a failed upgrade.
    pub fn wait(&mut self) -> MachineResult<Option<String>> {
        let Some(worker) = self.worker.take() else {
            return Ok(None);
        };
        Ok(worker
            .join()
            .map_err(|_| "Agent37 tunnel thread stopped")??)
    }
}
impl RemoteTunnel for Agent37Tunnel {
    fn target(&self) -> &SshTarget {
        &self.target
    }
    fn close(&mut self) -> MachineResult<()> {
        self.stop.store(true, Ordering::Release);
        self.wait().map(|_| ())
    }
}
impl Drop for Agent37Tunnel {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

/// Bind loopback only. Accept once, then discard the listener, even if the
/// upgrade fails. Closing joins both the bridge and any in-flight opener.
pub fn open_tunnel(options: TunnelOptions, env: &WorktreeEnv) -> MachineResult<Agent37Tunnel> {
    options.route(env)?;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    let addr = listener.local_addr()?;
    let mut args = vec!["-p".into(), addr.port().to_string()];
    super::config::ephemeral_args(&mut args, options.ssh_key_path.as_deref());
    let target = SshTarget {
        destination: format!("{}@127.0.0.1", options.ssh_user),
        args,
        env: Some(env.vars().clone()),
        ssh: None,
    };
    let env = owned_env(env);
    let stop = Arc::new(AtomicBool::new(false));
    let cancel = stop.clone();
    let worker = thread::Builder::new().spawn(move || {
        while !cancel.load(Ordering::Acquire) {
            match listener.accept() {
                Ok((mut input, _)) => {
                    drop(listener);
                    input.set_nonblocking(true)?;
                    input.set_nodelay(true)?;
                    let mut output = input.try_clone()?;
                    return run_tunnel(&options, &env, &mut input, &mut output, &cancel);
                }
                Err(e) if pending(&e) => thread::sleep(TICK),
                Err(e) => return Err(e.into()),
            }
        }
        Ok(None)
    })?;
    Ok(Agent37Tunnel {
        target,
        addr,
        stop,
        worker: Some(worker),
    })
}
fn pending(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
    )
}

struct Opening<'a> {
    options: &'a TunnelOptions,
    env: &'a WorktreeEnv,
    proxy: Option<Url>,
    key: &'a str,
    start: Instant,
    abort: AtomicBool,
    /// The last answer that said "not yet".
    waits_on: Mutex<Option<String>>,
}
impl Opening<'_> {
    /// Agent37 says `running` before its gateway reaches the machine, and answers 502, 503 or 504
    /// until then (032-1091). No byte of SSH has left by then, so the upgrade may be asked again.
    /// `run_tunnel` ends it at `connect_timeout`, or at once when SSH leaves.
    fn open(&self) -> Result<Option<(Stream, Vec<u8>)>, LocalError> {
        let mut waited = false;
        loop {
            match self.upgrade() {
                Ok(None) => waited = true,
                Err(_) if waited && self.over() => return Err(self.late()),
                done => return done,
            }
            let asked = Instant::now();
            while asked.elapsed() < PAUSE {
                if self.abort.load(Ordering::Acquire) {
                    return Ok(None);
                }
                thread::sleep(TICK);
            }
        }
    }
    fn over(&self) -> bool {
        self.start.elapsed() >= self.options.connect_timeout
    }
    /// Names the answer the wait was for: "no answer" would hide it.
    fn late(&self) -> LocalError {
        let host = &self.options.host;
        match self.waits_on.lock().expect("the last answer").as_ref() {
            Some(e) => local(format!(
                "tunnel to {host}: refused: {e} until the time was up"
            )),
            None => local(format!("tunnel to {host}: no upgrade answer in time")),
        }
    }
    /// None when the gateway does not reach the machine yet.
    fn upgrade(&self) -> Result<Option<(Stream, Vec<u8>)>, LocalError> {
        let o = self.options;
        let host = &o.host;
        let stream = open_endpoint(
            host,
            o.port,
            Some(&Trust::System),
            self.proxy.as_ref(),
            self.env,
            o.connect_timeout,
            Some(&self.abort),
        )
        .map_err(|e| local(format!("tunnel to {host}:{}: {e}", o.port)))?;
        stream.tcp().set_nodelay(true)?;
        let deadline = Deadline {
            timeout: o.connect_timeout,
            cancel: Some(&self.abort),
            what: host.clone(),
            expired: "no upgrade answer in time".into(),
            start: self.start,
        };
        deadline
            .run(stream, |mut s| {
                let (key, req) = upgrade_request(host, self.key)?;
                s.write_all(req.as_bytes())?;
                s.flush()?;
                let mut head: Vec<u8> = Vec::new();
                let mut buf = [0; 8192];
                loop {
                    let limit = buf.len().min(65536 - head.len());
                    let n = s.read(&mut buf[..limit])?;
                    if n == 0 {
                        return Err(local("closed during the upgrade"));
                    }
                    let from = head.len().saturating_sub(3);
                    head.extend_from_slice(&buf[..n]);
                    if !head[from..].windows(4).any(|w| w == b"\r\n\r\n") && head.len() < 65536 {
                        continue;
                    }
                    match upgrade_answer(&head, &key) {
                        Ok(Some(rest)) => return Ok(Some((s, rest.to_vec()))),
                        Ok(None) => (),
                        Err(e) if matches!(e.as_str(), "HTTP 502" | "HTTP 503" | "HTTP 504") => {
                            *self.waits_on.lock().expect("the last answer") = Some(e);
                            return Ok(None);
                        }
                        Err(e) => return Err(local(format!("refused: {e}"))),
                    }
                    if head.len() >= 65536 {
                        return Err(local("no end to the upgrade answer"));
                    }
                }
            })
            .map_err(|e| local(format!("tunnel to {host}: {e}")))
    }
}

/// 026 D7.3.2. Both streams must be nonblocking (WouldBlock on backpressure).
/// Map Err to exit 255, Ok to 0; print the error or optional one-line diagnostic.
pub fn run_tunnel(
    o: &TunnelOptions,
    env: &WorktreeEnv,
    input: &mut impl Read,
    output: &mut impl Write,
    cancel: &AtomicBool,
) -> Outcome {
    if cancel.load(Ordering::Acquire) {
        return Ok(None);
    }
    let proxy = o.route(env)?;
    let key = api_key(&o.key_env, proxy.is_some(), env)?;
    let opening = Opening {
        options: o,
        env,
        proxy,
        key,
        start: Instant::now(),
        abort: AtomicBool::new(false),
        waits_on: Mutex::new(None),
    };
    let mut early = Vec::new();
    let opened = thread::scope(|scope| {
        let worker = thread::Builder::new().spawn_scoped(scope, || opening.open())?;
        let mut buf = [0; 16384];
        while !worker.is_finished() {
            let timeout = opening.over();
            let mut ended = cancel.load(Ordering::Acquire);
            if !ended && !timeout && early.len() < 1 << 20 {
                match input.read(&mut buf) {
                    Ok(0) => ended = true,
                    Ok(n) => {
                        early.extend_from_slice(&buf[..n]);
                        continue;
                    }
                    Err(e) => ended = !pending(&e),
                }
            }
            if ended || timeout {
                opening.abort.store(true, Ordering::Release);
                let _ = worker.join();
                if ended {
                    return Ok(None);
                }
                return Err(opening.late());
            }
            thread::sleep(TICK);
        }
        worker.join().map_err(|_| local("tunnel opener stopped"))?
    })?;
    let Some((mut stream, rest)) = opened else {
        return Ok(None);
    };
    stream.tcp().set_nonblocking(true)?;
    bridge::pump(&opening, &mut stream, input, output, cancel, &early, &rest)
        .map(|note| note.map(|s| format!("tunnel to {}: {s}", o.host)))
        .map_err(|e| local(format!("tunnel to {}: {e}", o.host)))
}
