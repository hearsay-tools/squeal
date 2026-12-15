use super::{LocalError, local, proxy_name};
use crate::providers::http::{Deadline, Stream, Trust, authority, head, secure};
use base64::{Engine, engine::general_purpose::STANDARD};
use percent_encoding::percent_decode_str;
use squeal_worktree::WorktreeEnv;
use std::{
    io::{BufReader, Write},
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};
use url::Url;

/// Returns the tunnel after the CONNECT headers, preserving all subsequent bytes.
pub fn connect_through(
    proxy: &Url,
    host: &str,
    port: u16,
    env: &WorktreeEnv,
    timeout: Duration,
    cancel: Option<&AtomicBool>,
) -> Result<Stream, LocalError> {
    let authority = authority(host, port)?;
    let name = proxy_name(proxy);
    let what = format!("proxy {name}");
    let deadline = Deadline {
        timeout,
        cancel,
        what: what.clone(),
        expired: format!("{what} did not answer within {} ms", timeout.as_millis()),
        start: Instant::now(),
    };
    let proxy_host = proxy
        .host_str()
        .filter(|_| matches!(proxy.scheme(), "http" | "https"))
        .ok_or_else(|| local("invalid proxy URL"))?;
    let mut msg = format!("CONNECT {authority} HTTP/1.1\r\nHost: {authority}\r\n");
    if !proxy.username().is_empty() {
        let login = format!(
            "{}:{}",
            proxy.username(),
            proxy.password().unwrap_or_default()
        );
        let user = percent_decode_str(&login)
            .decode_utf8()
            .map_err(|_| local("invalid proxy credential encoding"))?;
        msg.push_str(&format!(
            "Proxy-Authorization: Basic {}\r\n",
            STANDARD.encode(user.as_bytes())
        ));
    }
    msg.push_str("\r\n");
    let socket = deadline
        .dial(proxy_host, proxy.port_or_known_default().unwrap())
        .and_then(|socket| {
            deadline.run(socket, |socket| {
                let mut stream = if proxy.scheme() == "https" {
                    secure(socket, proxy_host, &Trust::System, env)?
                } else {
                    socket
                };
                stream.write_all(msg.as_bytes())?;
                stream.flush()?;
                // Do not eat bytes of the tunneled protocol in a disposable reader.
                let answer = head(&mut BufReader::with_capacity(1, &mut stream))?;
                if answer.status != 200 {
                    return Err(local(format!(
                        "{what} refused CONNECT {authority}: {}",
                        answer.status
                    )));
                }
                Ok(stream)
            })
        });
    socket.map_err(|e| {
        if e.to_string().starts_with(&what) {
            e
        } else {
            local(format!("{what}: {e}"))
        }
    })
}
