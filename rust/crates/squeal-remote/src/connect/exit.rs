//! Pipe closure, leader exit and the last diagnostics can arrive in any order.
use super::Error;
use crate::remote_setup::trim;
use squeal_json::JsString;
use std::{
    os::unix::process::ExitStatusExt,
    process::ExitStatus,
    time::{Duration, Instant},
};

pub(super) const DRAIN: Duration = Duration::from_millis(200);
const TAIL: usize = 2000;

#[derive(Default)]
pub(super) struct Exit {
    since: Option<Instant>,
    status: Option<ExitStatus>,
    tail: Vec<u8>,
}

impl Exit {
    pub fn draining(&self) -> bool {
        self.since.is_some()
    }

    pub fn begin(&mut self) {
        self.since.get_or_insert_with(Instant::now);
    }

    pub fn append(&mut self, bytes: &[u8]) {
        self.tail.extend_from_slice(bytes);
        // Decode once, keeping enough bytes even for multibyte diagnostics.
        self.tail.drain(..self.tail.len().saturating_sub(4 * TAIL));
    }

    /// Drain after exit, or allow the leader to exit after EOF. Never wait
    /// indefinitely for pipes a shared master may have inherited.
    pub fn finished(
        &mut self,
        status: Option<ExitStatus>,
        stdout_eof: bool,
        stderr_eof: bool,
    ) -> bool {
        if status.is_some() || stdout_eof {
            self.begin();
        }
        self.status = status;
        (status.is_some() && stdout_eof && stderr_eof)
            || self.since.is_some_and(|start| start.elapsed() >= DRAIN)
    }

    pub fn reason(&self, runner: &str) -> Error {
        let what = match self.status {
            Some(status) => {
                let how = match status.code() {
                    Some(n) => format!("code {n}"),
                    None => format!("signal {}", signal(status.signal().unwrap_or_default())),
                };
                format!("exited ({how})")
            }
            None => "closed its pipes".into(),
        };
        self.with_tail(format!("the {runner} runner host {what}"))
    }

    pub fn with_tail(&self, message: String) -> Error {
        let mut reason = JsString::from(message);
        let units: Vec<_> = String::from_utf8_lossy(&self.tail).encode_utf16().collect();
        let tail = trim(&units[units.len().saturating_sub(TAIL)..]);
        if !tail.is_empty() {
            reason.push_str(": ");
            reason.push_js(&JsString::from_utf16(tail.to_vec()));
        }
        Error::lost(reason)
    }
}

fn signal(n: i32) -> String {
    macro_rules! names { ($($sig:ident),*)=> {match n { $(libc::$sig=>stringify!($sig).into(),)* _=>n.to_string() }} }
    names!(
        SIGHUP, SIGINT, SIGQUIT, SIGILL, SIGTRAP, SIGABRT, SIGBUS, SIGFPE, SIGKILL, SIGUSR1,
        SIGSEGV, SIGUSR2, SIGPIPE, SIGALRM, SIGTERM, SIGXCPU, SIGXFSZ, SIGVTALRM, SIGPROF, SIGSYS
    )
}
