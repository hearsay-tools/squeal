//! Pin all mutations and their status polls to one clone and registration.
use crate::exec_ssh::Signals;
use squeal_daemon::{
    launch,
    scratch::Scratch,
    socket::{self, Pong, Request},
};
use squeal_json::{Value, object};
use std::{
    io,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

const CALL: Duration = Duration::from_secs(2);

pub(crate) struct Daemon {
    layout: Scratch,
    owner: Pong,
    root: PathBuf,
    registration: String,
}

impl Daemon {
    pub(super) fn find(root: &Path, id: &str) -> Result<Option<Self>, String> {
        let by = Instant::now() + CALL;
        let (layout, owner) =
            match Scratch::open_live(root).and_then(|s| socket::ping(&s, by).map(|p| (s, p))) {
                Ok(pair) => pair,
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                    ) =>
                {
                    return Ok(None);
                }
                Err(e) => return Err(e.to_string()),
            };
        let stats = socket::call(&layout, &owner, &Request::Stats, by)
            .map_err(|e| e.to_string())?
            .map_err(|r| format!("{r:?}"))?;
        Ok(launch::registration(&stats, &owner.incarnation, id)
            .map_err(|e| e.to_string())?
            .map(|registration| Self {
                layout,
                owner,
                root: root.to_owned(),
                registration,
            }))
    }

    fn ask(&self, payload: Value, deadline: Instant) -> Result<Value, String> {
        let request = Request::Remote {
            root: self.root.clone(),
            registration: self.registration.clone(),
            payload,
        };
        socket::call(
            &self.layout,
            &self.owner,
            &request,
            deadline.min(Instant::now() + CALL),
        )
        .map_err(|e| e.to_string())?
        .map_err(|r| format!("{r:?}"))
    }

    pub fn reconcile(&self) -> Result<(), String> {
        self.action("exec-reconcile", None, None, Duration::from_secs(3))
            .map(|_| ())
    }
    pub fn begin(&self, token: &str, signals: &Signals) -> Result<Value, String> {
        self.action(
            "exec-begin",
            Some(token),
            Some(signals),
            Duration::from_secs(180),
        )
    }
    pub fn end(&self, token: &str) -> Result<Value, String> {
        self.action("exec-end", Some(token), None, Duration::from_secs(180))
    }
    fn action(
        &self,
        name: &str,
        token: Option<&str>,
        signals: Option<&Signals>,
        wait: Duration,
    ) -> Result<Value, String> {
        let started = Instant::now();
        let deadline = started + wait;
        let payload = match token {
            Some(t) => object! {"type"=>name,"token"=>t},
            None => object! {"type"=>name},
        };
        // A lost initial answer has no request id. Never replay it. Only a
        // status query with the original id is safe to repeat after loss.
        let mut reply = self.ask(payload, deadline)?;
        let id = reply["requestId"].clone();
        let mut told = false;
        let mut missed = false;
        while reply["settled"].as_bool() == Some(false) {
            if signals.is_some_and(|s| s.pending().is_some()) {
                return Err("stopped by a signal".into());
            }
            if Instant::now() >= deadline {
                return Err(format!("the daemon did not finish {name}"));
            }
            if signals.is_some() && !told && started.elapsed() >= Duration::from_secs(5) {
                eprintln!("squeal exec: the daemon is still bringing the remote tree up to date");
                told = true;
            }
            thread::sleep(Duration::from_millis(if token.is_some() {
                100
            } else {
                50
            }));
            let poll = object! {"type"=>format!("{name}-status"),"requestId"=>id.clone()};
            match self.ask(poll, deadline) {
                Ok(value) => {
                    reply = value;
                    missed = false;
                }
                Err(_) if !missed => missed = true,
                Err(e) => return Err(format!("the daemon stopped answering {name}: {e}")),
            }
        }
        if let Some(error) = reply["error"].as_str() {
            return Err(error.into());
        }
        Ok(reply["outcome"].clone())
    }
}
