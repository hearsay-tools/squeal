//! 011 C9: read the incarnation *before* the decision ping, and compare it
//! again under the write lock. A live handoff says nothing about who listens.
use super::{
    Duration, Instant, Io, POLL, Repo, Result, SOCKET, command, legacy, marks,
    native::{self, Started},
    now,
    store::{self, State},
};
use crate::{VERSION, serving};
use squeal_daemon::{
    scratch::Scratch,
    socket::{self, Lifecycle},
};
use squeal_json::object;
use std::thread;
mod report;

pub(super) fn run(repo: &Repo, io: &mut Io<'_>) -> Result<u8> {
    if repo.dir.join("store.sqlite").try_exists()? {
        squeal_daemon::writer::recovery::before_start(&repo.root)?;
    }
    marks::clear(repo, io)?;
    let first = repo.read()?;
    let discover = legacy::ping(repo, first.record.as_ref(), now(io))?;
    let before = repo.read()?;
    let record = before.record.as_ref();
    let ping = if discover.is_some() {
        legacy::ping(repo, record, now(io))?
    } else {
        None
    };
    let current = repo.read()?;
    let matches = ping
        .as_ref()
        .is_some_and(|p| record.is_some_and(|r| p.matches(r)));
    let stopping = ping.as_ref().is_some_and(|p| p.phase == "stopping");
    let registered = record.map(|r| r.from());
    let exit = registered.is_some()
        && registered == current.exit
        && registered == current.record.as_ref().map(|r| r.from());
    let mut from = if stopping {
        ping.as_ref().map(|p| p.version.clone())
    } else if exit {
        record.map(|r| r.version.clone())
    } else {
        current
            .live_claim(now(io))
            .map(|c| c.split('@').next().unwrap_or(c).to_owned())
    };
    let shutting_down =
        exit || (registered.is_some() && registered.as_deref() == current.live_claim(now(io)));
    let mut target =
        stopping || (shutting_down && matches && ping.as_ref().is_some_and(|p| p.phase == "ready"));
    if from.is_none()
        && matches
        && let Some(p) = &ping
        && p.phase == "ready"
        && p.older()
        && p.ask("step-down")
            .is_ok_and(|v| v["steppingDown"].as_bool() == Some(true))
    {
        target = true;
        from = Some(p.version.clone());
    }
    let began = Instant::now();
    if let Some(version) = from {
        let old = if stopping && !matches {
            before.live_claim(now(io)).map(str::to_owned)
        } else {
            registered.or_else(|| before.live_claim(now(io)).map(str::to_owned))
        };
        // Reconfirm a target after the liveness read, but never redirect a
        // stop to what replaced the pinned endpoint during that read.
        if let Some(p) = &ping
            && p.current()
            && p.ask("ping").is_ok_and(|v| {
                v["startedAt"] == p.at
                    && v["squealVersion"].as_str() == Some(&p.version)
                    && v["pid"] == p.pid
                    && (v["phase"].as_str() == Some(&p.phase) || v["phase"] == "stopping")
            })
            && target
            && repo.read()?.record.map(|r| r.from()) == before.record.as_ref().map(|r| r.from())
        {
            let _ = p.ask("stop");
        }
        let handoff = Handoff {
            old,
            version,
            at: ping
                .as_ref()
                .filter(|_| target)
                .map(|p| p.at)
                .or_else(|| record.map(|r| r.at)),
            began,
        };
        return handoff.finish(repo, io);
    }
    if let Some(p) = ping {
        let _ = p.ask("resume");
        return report::served(repo, io, "alive", Some(&p), false);
    }
    if let Ok(s) = Scratch::open_live(&repo.root)
        && let Ok(owner) = socket::ping(&s, Instant::now() + SOCKET)
        && owner.lifecycle == Lifecycle::Stopping
    {
        return Handoff {
            old: None,
            at: None,
            version: owner.version,
            began,
        }
        .finish(repo, io);
    }
    let mut ask = Instant::now();
    let mut busy = false;
    while !store::free(repo)? {
        if let Some(p) = legacy::ping(repo, record, now(io))?
            && p.phase == "ready"
        {
            return report::served(repo, io, "alive", Some(&p), false);
        }
        // 032-436: this root's own native owner holds it while registered.
        if Instant::now() >= ask {
            if super::stop::native_holds(repo, &mut busy)? {
                break;
            }
            ask = Instant::now() + super::stop::NATIVE_EVERY;
        }
        if began.elapsed() >= Duration::from_secs(30) {
            if busy {
                return Err(kept_busy(repo).into());
            }
            return Err(unreachable(repo).into());
        }
        thread::sleep(POLL);
    }
    serve_native(repo, io, None)
}
fn serve_native(repo: &Repo, io: &mut Io<'_>, handoff: Option<&Handoff>) -> Result<u8> {
    let end = Instant::now() + native::WAIT;
    let end = handoff.map_or(end, Handoff::deadline);
    let copied = repo.copied();
    if copied.is_some() {
        writeln!(
            io.stderr,
            "squeal: taking over the results of the stable release for {}, once for this worktree; this can take some seconds",
            repo.root.display()
        )?;
        io.stderr.flush()?;
    }
    let _intent = super::guard::starting(repo, end)?;
    match native::start(repo, end, copied) {
        Ok(Started::Serving(word, registration)) => {
            if let Err(e) = marks::served(repo, &registration) {
                writeln!(
                    io.stderr,
                    "squeal: could not check for a stop mark: {e}; run `{} start` again",
                    command(io)
                )?;
            }
            if let Some(h) = handoff {
                h.complete(repo)?;
                h.report(repo, io, true)
            } else {
                report::served(repo, io, word, None, true)
            }
        }
        Ok(Started::Starting(pid)) if handoff.is_none() => {
            writeln!(
                io.stderr,
                "squeal: the daemon spawned for {} (pid {pid}) is still starting: it has not answered after 30 s; `{} status` says when it serves",
                repo.root.display(),
                command(io)
            )?;
            Ok(3)
        }
        Ok(Started::Starting(_)) => Err("the successor is still starting".into()),
        Err(e) if e.is::<native::Left>() && marks::stopped_since(repo) => Err(format!(
            "a later `{cmd} stop` ended this start of the daemon for {}; run `{cmd} start` again if you want it",
            repo.root.display(),
            cmd = command(io)
        )
        .into()),
        Err(e) if e.downcast_ref().is_some_and(serving::is_full) => Err(e),
        Err(e) if e.downcast_ref().is_some_and(serving::is_busy) => Err(kept_busy(repo).into()),
        Err(e) if native::timed_out(e.as_ref()) => Err(unreachable(repo).into()),
        Err(e) => Err(format!(
            "no daemon could be reached or started for {}: {e}",
            repo.root.display()
        )
        .into()),
    }
}
/// After a start waited its whole time. 032-713: who holds the clone's lock?
fn unreachable(repo: &Repo) -> String {
    let pids = super::stop::process::openers(&repo.dir.join(native::LIFETIME));
    let why = match pids[..] {
        [] => "it did not become ready in time".into(),
        [pid] => format!(
            "pid {pid} holds the lock of its daemon and does not answer; if `squeal stop` cannot end it, end that process, then run `squeal start` again"
        ),
        _ => format!("pids {pids:?} have the lock of its daemon open and do not answer"),
    };
    format!(
        "no daemon could be reached or started for {}: {why}",
        repo.root.display()
    )
}
fn kept_busy(repo: &Repo) -> String {
    let e = serving::busy();
    format!(
        "the start for {} is not confirmed: {e}",
        repo.root.display()
    )
}
struct Handoff {
    old: Option<String>,
    at: Option<i64>,
    version: String,
    began: Instant,
}
impl Handoff {
    fn deadline(&self) -> Instant {
        self.began + Duration::from_secs(90)
    }
    fn claim(&self, repo: &Repo, at: i64) -> Result<()> {
        if repo.db()?.is_none() {
            return Ok(());
        }
        repo.change(|db| {
            let state = repo.state(db)?;
            if let Some(record) = state.record {
                let from = record.from();
                if Some(&from) == self.old.as_ref()
                    && state.claim["boundAt"]
                        .as_i64()
                        .is_none_or(|bound| bound <= at)
                {
                    let claim = object! {"from"=>from,"at"=>at,"to"=>VERSION,"boundAt"=>at+130000};
                    store::set(db, &repo.key("daemon-handoff"), &claim)?;
                }
            }
            Ok(())
        })
    }
    fn complete(&self, repo: &Repo) -> Result<()> {
        let state = repo.read()?;
        if state.claim.is_null() && state.exit.is_none() {
            return Ok(());
        }
        repo.change(|db| {
            let current = repo.state(db)?;
            if let Some(r) = &current.record
                && Some(r.from()) != self.old
            {
                return Ok(());
            }
            if current.claim == state.claim
                && self.old.is_some()
                && current.claim["from"].as_str() == self.old.as_deref()
            {
                store::set(db, &repo.key("daemon-handoff"), &squeal_json::Value::Null)?;
            }
            if self.old.is_some() && current.exit == self.old {
                store::set(db, &repo.key("daemon-exit"), &squeal_json::Value::Null)?;
            }
            Ok(())
        })
    }
    fn follows(&self, p: &legacy::Ping, state: &State) -> bool {
        if p.phase != "ready" || p.older() {
            return false;
        }
        let Some(record) = &state.record else {
            return false;
        };
        if !p.matches(record) || !p.current() {
            return false;
        }
        if self.at != Some(p.at) {
            return true;
        }
        match &self.old {
            Some(old) => record.from() != *old,
            None => p.version != self.version,
        }
    }
    fn finish(&self, repo: &Repo, io: &mut Io<'_>) -> Result<u8> {
        self.claim(repo, now(io)).map_err(|e|format!(
            "could not claim the handoff from the stopping daemon for {}: {e}; no daemon started: run `{} start` again",
            repo.root.display(),command(io)
        ))?;
        loop {
            let state = repo.read()?;
            let listener = legacy::ping(repo, state.record.as_ref(), now(io))?;
            if let Some(p) = listener {
                if self.follows(&p, &repo.read()?) {
                    return self.report(repo, io, false);
                }
            } else if (store::free(repo)? || super::stop::native_holds(repo, &mut false)?)
                && (state.record.is_none() || state.record.as_ref().map(|r| r.from()) == self.old)
            {
                // No legacy lock waiter is ever spawned. The native launcher
                // uses a single-flight lock even on the free-lock fallback.
                return serve_native(repo, io, Some(self));
            }
            if Instant::now() >= self.deadline() {
                return Err(format!(
                    "the {} daemon for {} did not hand over to Squeal {} or later after 90 s",
                    self.version,
                    repo.root.display(),
                    VERSION
                )
                .into());
            }
            thread::sleep(POLL);
        }
    }
    fn report(&self, repo: &Repo, io: &mut Io<'_>, native: bool) -> Result<u8> {
        let root = repo.root.display();
        writeln!(
            io.stdout,
            "Squeal daemon started for {root}, after the {} daemon handed over in {:.1} s\n",
            self.version,
            self.began.elapsed().as_secs_f64()
        )?;
        report::served(repo, io, "", None, native)
    }
}
