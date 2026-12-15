//! One bounded HTTP/1.1 exchange per fresh connection. Raw streams also
//! support upgrades; use `Stream::tcp()` for polling and shutdown only.
mod response;
mod stream;
mod tls;
pub use super::proxy::LocalError;
use super::proxy::{ProxyChoice, connect_through, local, resolve_proxy};
pub use response::Response;
pub(crate) use response::head;
use squeal_worktree::WorktreeEnv;
use std::{
    io::{BufReader, Write},
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};
pub(crate) use stream::Deadline;
pub use stream::{Stream, TlsStream};
pub use tls::Trust;
pub(crate) use tls::secure;
use url::Url;

pub fn authority(host: &str, port: u16) -> Result<String, LocalError> {
    let host = host.trim_matches(['[', ']']);
    if host.contains(':') && host.parse::<std::net::Ipv6Addr>().is_ok() {
        return Ok(format!("[{host}]:{port}"));
    }
    if host.is_empty()
        || host
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || ":@/?#[]\\".contains(c))
    {
        return Err(local("invalid endpoint host"));
    }
    Ok(format!("{host}:{port}"))
}
/// `None` trust explicitly requests plain TCP. Insecure still performs TLS.
pub fn open_endpoint(
    host: &str,
    port: u16,
    trust: Option<&Trust>,
    proxy: Option<&Url>,
    env: &WorktreeEnv,
    timeout: Duration,
    cancel: Option<&AtomicBool>,
) -> Result<Stream, LocalError> {
    let what = authority(host, port)?;
    let tunnel = proxy
        .map(|p| connect_through(p, host, port, env, timeout, cancel))
        .transpose()?;
    let protocol = if trust.is_some() { "TLS " } else { "" };
    let deadline = Deadline {
        timeout,
        cancel,
        what,
        expired: format!("no {protocol}connection within {} ms", timeout.as_millis()),
        start: Instant::now(),
    };
    let stream = match tunnel {
        Some(s) => s,
        None => deadline.dial(host, port)?,
    };
    if let Some(trust) = trust {
        deadline.run(stream, |s| secure(s, host, trust, env))
    } else {
        Ok(stream)
    }
}

pub struct Request<'a> {
    pub host: &'a str,
    pub port: u16,
    pub method: &'a str,
    pub path: &'a str,
    pub headers: Vec<(&'a str, &'a str)>,
    pub body: Option<&'a [u8]>,
}
impl<'a> Request<'a> {
    pub fn new(host: &'a str, port: u16, method: &'a str, path: &'a str) -> Self {
        Self {
            host,
            port,
            method,
            path,
            headers: Vec::new(),
            body: None,
        }
    }
    fn encode(&self) -> Result<String, LocalError> {
        let token = |s: &str| {
            !s.is_empty()
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&c))
        };
        if !token(self.method)
            || !self.path.starts_with('/')
            || self
                .path
                .chars()
                .any(|c| c.is_control() || c.is_whitespace())
        {
            return Err(local("invalid request target"));
        }
        let mut out = format!("{} {} HTTP/1.1\r\n", self.method, self.path);
        if !self
            .headers
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("host"))
        {
            out.push_str(&format!("Host: {}\r\n", authority(self.host, self.port)?));
        }
        for (k, v) in &self.headers {
            if !token(k)
                || v.chars().any(char::is_control)
                || matches!(
                    k.to_ascii_lowercase().as_str(),
                    "content-length" | "transfer-encoding" | "proxy-authorization" | "connection"
                )
            {
                return Err(local("invalid HTTP header"));
            }
            out.push_str(&format!("{k}: {v}\r\n"));
        }
        if let Some(body) = self.body {
            out.push_str(&format!("Content-Length: {}\r\n", body.len()));
        }
        out.push_str("Connection: close\r\n\r\n");
        Ok(out)
    }
}
/// HTTPS, resolving the route from the registration. Use `exchange` for
/// already resolved routes (including credentials chosen according to route).
pub fn request(
    req: Request<'_>,
    trust: &Trust,
    choice: &ProxyChoice,
    env: &WorktreeEnv,
    timeout: Duration,
    cancel: Option<&AtomicBool>,
) -> Result<Response, LocalError> {
    let proxy = resolve_proxy(req.host, req.port, choice, env)?;
    exchange(req, Some(trust), proxy.as_ref(), env, timeout, cancel)
}
pub fn exchange(
    req: Request<'_>,
    trust: Option<&Trust>,
    proxy: Option<&Url>,
    env: &WorktreeEnv,
    timeout: Duration,
    cancel: Option<&AtomicBool>,
) -> Result<Response, LocalError> {
    let msg = req.encode()?;
    let socket = open_endpoint(req.host, req.port, trust, proxy, env, timeout, cancel)?;
    let deadline = Deadline {
        timeout,
        cancel,
        what: authority(req.host, req.port)?,
        expired: format!("no answer within {} ms", timeout.as_millis()),
        start: Instant::now(),
    };
    deadline.run(socket, |mut s| {
        s.write_all(msg.as_bytes())?;
        if let Some(body) = req.body {
            s.write_all(body)?;
        }
        s.flush()?;
        response::read(&mut BufReader::new(s), req.method == "HEAD")
    })
}
