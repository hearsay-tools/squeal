use super::*;
use squeal_daemon::socket::Kept;

/// The command's own time can be over when it leaves its request.
const LEAVE: Duration = Duration::from_secs(2);

#[derive(Debug)]
struct Pending(String);
impl std::fmt::Display for Pending {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Pending {}
pub(in crate::run) fn pending(e: &io::Error) -> bool {
    e.get_ref().is_some_and(|e| e.is::<Pending>())
}

impl Plan {
    fn request(&self) -> Kept {
        match self.args.mode {
            Mode::All | Mode::Fast => Kept::All {
                fast: self.args.mode == Mode::Fast,
                force: self.args.force,
            },
            Mode::Slow => Kept::Group("slow".into()),
            Mode::Group if self.args.paths.is_empty() => Kept::Group(self.args.name.clone()),
            Mode::Group => Kept::Paths {
                group: self.args.name.clone(),
                paths: self.args.paths.clone(),
            },
        }
    }
    // Keep an oversized live --base selection usable even when its paths
    // do not fit in the one bounded message for a startup request.
    fn fits(&self) -> bool {
        let paths = &self.args.paths;
        paths.len() <= 1024
            && paths.iter().all(|p| p.len() <= 4096)
            && paths
                .iter()
                .map(|p| squeal_json::to_string(&Value::from(p.as_str())).len() + 1)
                .sum::<usize>()
                <= 220 * 1024
    }
    fn pending(&self, id: &str) -> io::Error {
        let what = match self.args.mode {
            Mode::Group => format!("group {}", self.args.name),
            Mode::Slow => "group slow".into(),
            Mode::All => "run --all".into(),
            Mode::Fast => "run --fast".into(),
        };
        let deadline = if self.args.wait.is_some() {
            "the deadline passed; "
        } else {
            ""
        };
        io::Error::other(Pending(format!(
            "{deadline}the daemon has request {id} for {what} and runs it once the test files are listed"
        )))
    }
}
impl Live {
    /// A caller lost to Ctrl-C cannot come back to leave its request later.
    /// Only a local listing in progress needs a ticket (032-1141).
    pub(in crate::run) fn reserve(&self, plan: &Plan, io: &Io<'_>) -> io::Result<Option<String>> {
        // Do not admit a remote run locally, even before its engine is ready.
        if plan.lint.is_some()
            || !plan.fits()
            || matches!(
                crate::exec::plan(Some(&plan.root), io),
                crate::exec::Plan::Remote(_)
            )
        {
            return Ok(None);
        }
        let reply = self
            .send(|root, registration| Request::Explicit {
                root,
                registration,
                action: Explicit::Reserve(plan.request()),
            })
            .map_err(unconfirmed)?;
        if reply["full"].as_bool() == Some(true) {
            return Err(io::Error::other(
                "the daemon could not keep the request: the pending list is full",
            ));
        }
        Ok(reply["id"].as_str().map(String::from))
    }
    /// Never queue twice if this client lost the handoff.
    pub(in crate::run) fn claim(&self, plan: &Plan, id: &str) -> io::Result<()> {
        if Instant::now() + SOON >= self.end {
            return Err(plan.pending(id));
        }
        let reply = self
            .send(|root, registration| Request::Explicit {
                root,
                registration,
                action: Explicit::Claim(id.into()),
            })
            .map_err(unconfirmed)?;
        if reply["claimed"].as_bool() != Some(true) {
            return Err(plan.pending(id));
        }
        Ok(())
    }
    /// 026 D21.4: a remote waiting for a pool, or a listing started after
    /// the first look, can also outlive this client.
    pub(in crate::run) fn kept(
        &self,
        plan: &Plan,
        ticket: Option<&str>,
        e: io::Error,
    ) -> io::Error {
        if let Some(id) = ticket {
            if serving::is_ended(&e) {
                return io::Error::other(format!(
                    "the daemon stopped before request {id} was taken: {e}"
                ));
            }
            return plan.pending(id);
        }
        let late = e.kind() == io::ErrorKind::TimedOut && !serving::is_busy(&e);
        let unbound = e.kind() == io::ErrorKind::Other && !serving::is_ended(&e);
        if !(late || unbound) || plan.lint.is_some() {
            return e;
        }
        if !plan.fits() {
            return unconfirmed(e);
        }
        let request = Request::Explicit {
            root: self.root.clone(),
            registration: self.registration.clone(),
            action: Explicit::Keep(plan.request()),
        };
        let by = Instant::now() + LEAVE;
        let reply = serving::answered(by, || ask(&self.layout, &self.owner, &request, by));
        let Some(reply) = reply.ok().filter(|r| r["kept"].as_bool() == Some(true)) else {
            return unconfirmed(e);
        };
        if reply["bound"].as_bool() == Some(true) {
            return plan.pending(reply["id"].as_str().unwrap_or(""));
        }
        if late {
            io::Error::other(
                "the deadline passed while a free pool was looked for; the request runs once a lease is claimed",
            )
        } else {
            io::Error::other(format!("{e}; the request runs once a lease is claimed"))
        }
    }
}

fn unconfirmed(e: io::Error) -> io::Error {
    if e.kind() == io::ErrorKind::TimedOut && !serving::is_busy(&e) {
        io::Error::other("the deadline passed and the daemon did not confirm keeping the request")
    } else {
        e
    }
}
