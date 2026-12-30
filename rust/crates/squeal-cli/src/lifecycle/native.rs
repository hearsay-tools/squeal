//! Clone protocol: every action is fenced by the greeting, and every
//! worktree action by its registration. Only remove asks the clone to exit.
use super::{Duration, Instant, POLL, Repo, Result, SOCKET, absent, stat};
use crate::{failed_runner, serving};
use squeal_daemon::{
    launch::{self, LiveLaunch, Registration, Target},
    scratch::Scratch,
    socket::{self, Lifecycle, Pong, Refusal, Request},
};
use squeal_json::Value;
use std::{collections::BTreeSet, fs, io, os::unix::fs::OpenOptionsExt, thread};

pub(super) enum Started {
    /// The word for the report, and the registration that serves.
    Serving(&'static str, String),
    Starting(u32),
}
fn retire_timeout() -> io::Error {
    io::Error::new(
        io::ErrorKind::TimedOut,
        "the call's wait ended while a stopped commit worktree was retiring",
    )
}

trait RetireOps {
    fn ping(&mut self, end: Instant) -> io::Result<Pong>;
    fn stats(
        &mut self,
        owner: &Pong,
        end: Instant,
    ) -> io::Result<std::result::Result<Value, Refusal>>;
    fn unregister(
        &mut self,
        owner: &Pong,
        registration: String,
        end: Instant,
    ) -> io::Result<std::result::Result<Value, Refusal>>;
    fn shutdown(
        &mut self,
        owner: &Pong,
        end: Instant,
    ) -> io::Result<std::result::Result<Value, Refusal>>;
    /// Ends an owner that still starts, and never one that serves.
    fn abandon(
        &mut self,
        owner: &Pong,
        end: Instant,
    ) -> io::Result<std::result::Result<Value, Refusal>>;
    fn held(&mut self) -> Result<bool>;
}

struct LiveRetireOps<'a> {
    repo: &'a Repo,
    scratch: Scratch,
}

impl RetireOps for LiveRetireOps<'_> {
    fn ping(&mut self, end: Instant) -> io::Result<Pong> {
        socket::ping_any(&self.scratch, end.min(Instant::now() + SOCKET))
    }
    fn stats(
        &mut self,
        owner: &Pong,
        end: Instant,
    ) -> io::Result<std::result::Result<Value, Refusal>> {
        socket::call(&self.scratch, owner, &Request::Stats, end)
    }
    fn unregister(
        &mut self,
        owner: &Pong,
        registration: String,
        end: Instant,
    ) -> io::Result<std::result::Result<Value, Refusal>> {
        let op = Request::Unregister {
            root: self.repo.root.clone(),
            registration,
        };
        socket::call(&self.scratch, owner, &op, end)
    }
    fn shutdown(
        &mut self,
        owner: &Pong,
        end: Instant,
    ) -> io::Result<std::result::Result<Value, Refusal>> {
        socket::call(&self.scratch, owner, &Request::Shutdown, end)
    }
    fn abandon(
        &mut self,
        owner: &Pong,
        end: Instant,
    ) -> io::Result<std::result::Result<Value, Refusal>> {
        socket::call(&self.scratch, owner, &Request::Abandon, end)
    }
    fn held(&mut self) -> Result<bool> {
        held(self.repo)
    }
}

fn disconnected(err: &io::Error) -> bool {
    matches!(
        err.kind(),
        io::ErrorKind::ConnectionReset | io::ErrorKind::UnexpectedEof
    )
}

enum StatsStep {
    State(Registration),
    Resolved(bool),
}

fn yield_or_timeout(ops: &mut impl RetireOps, end: Instant) -> Result<bool> {
    if !ops.held()? {
        return Ok(true);
    }
    if Instant::now() >= end {
        return Err(retire_timeout().into());
    }
    Ok(false)
}

/// Verify a successor incarnation read-only: only `Absent` proves the target
/// is retired; `Retiring` / non-Ready yields while recording `id` in `attempted`
/// so a later retry never unregisters a replacement; `Active` fails closed.
fn verify_successor_readonly(
    ops: &mut impl RetireOps,
    after: &Pong,
    id: &str,
    end: Instant,
    attempted: &mut BTreeSet<String>,
) -> Result<bool> {
    attempted.insert(id.to_owned());
    if after.lifecycle != Lifecycle::Ready {
        return Ok(false);
    }
    match ops.stats(after, end) {
        Ok(Ok(stats)) => match launch::registration_state(&stats, &after.incarnation, id)? {
            Registration::Absent => Ok(true),
            Registration::Retiring(_) => Ok(false),
            Registration::Active(_) => {
                Err("successor daemon holds an active registration for this checkout".into())
            }
        },
        Ok(Err(Refusal::Unavailable)) => match ops.ping(end) {
            Ok(now) if now.lifecycle != Lifecycle::Ready => Ok(false),
            Err(e) if absent(&e) || disconnected(&e) => yield_or_timeout(ops, end),
            Err(e) if e.kind() == io::ErrorKind::TimedOut || Instant::now() >= end => {
                Err(retire_timeout().into())
            }
            Err(e) => Err(e.into()),
            Ok(_) => Err("daemon refused request: Unavailable".into()),
        },
        Ok(Err(why)) => Err(format!("daemon refused request: {why:?}").into()),
        Err(e) if e.kind() == io::ErrorKind::TimedOut || Instant::now() >= end => {
            Err(retire_timeout().into())
        }
        Err(e) if disconnected(&e) => yield_or_timeout(ops, end),
        Err(e) => Err(e.into()),
    }
}

/// Re-ping after `Refusal::Unavailable` to distinguish a daemon that entered
/// `Stopping` (or exited) between `ping` and the greeting from a genuine
/// refusal by a still-`Ready` daemon. Never replays any mutation.
fn unavailable_stopping(
    ops: &mut impl RetireOps,
    owner: &Pong,
    id: &str,
    end: Instant,
    attempted: &mut BTreeSet<String>,
) -> Result<Option<bool>> {
    match ops.ping(end) {
        Ok(after) if after.incarnation != owner.incarnation => Ok(Some(verify_successor_readonly(
            ops, &after, id, end, attempted,
        )?)),
        Ok(after) if after.lifecycle != Lifecycle::Ready => Ok(Some(false)),
        Ok(_) => Ok(None),
        Err(e) if absent(&e) || disconnected(&e) => Ok(Some(yield_or_timeout(ops, end)?)),
        Err(e) if e.kind() == io::ErrorKind::TimedOut || Instant::now() >= end => {
            Err(retire_timeout().into())
        }
        Err(e) => Err(e.into()),
    }
}

fn check_stats_once(
    ops: &mut impl RetireOps,
    owner: &Pong,
    id: &str,
    end: Instant,
    attempted: &mut BTreeSet<String>,
) -> Result<StatsStep> {
    match ops.stats(owner, end) {
        Ok(Ok(stats)) => Ok(StatsStep::State(launch::registration_state(
            &stats,
            &owner.incarnation,
            id,
        )?)),
        Ok(Err(Refusal::Unavailable)) => {
            match unavailable_stopping(ops, owner, id, end, attempted)? {
                Some(done) => Ok(StatsStep::Resolved(done)),
                None => Err("daemon refused request: Unavailable".into()),
            }
        }
        Ok(Err(why)) => Err(format!("daemon refused request: {why:?}").into()),
        Err(e) if e.kind() == io::ErrorKind::TimedOut || Instant::now() >= end => {
            Err(retire_timeout().into())
        }
        Err(e) if disconnected(&e) => Ok(StatsStep::Resolved(yield_or_timeout(ops, end)?)),
        Err(e) => Err(e.into()),
    }
}

/// Non-waiting retirement step for dead commit-checkout sweeps held under
/// `checkouts.lock`. Returns `Ok(true)` once the registration is proven absent
/// (safe to remove the dead checkout immediately), `Ok(false)` when retirement
/// is in progress so the caller MUST drop `checkouts.lock` before waiting and
/// re-observing, or a typed `io::ErrorKind::TimedOut` when `end` expires.
/// Never sleeps under `checkouts.lock` and never replays an uncertain unregister.
fn retire_nonblocking_with(
    ops: &mut impl RetireOps,
    id: &str,
    end: Instant,
    attempted: &mut BTreeSet<String>,
) -> Result<bool> {
    if Instant::now() >= end {
        return Err(retire_timeout().into());
    }
    let owner = match ops.ping(end) {
        Ok(owner) => owner,
        Err(e) if absent(&e) || disconnected(&e) => return yield_or_timeout(ops, end),
        Err(e) if e.kind() == io::ErrorKind::TimedOut || Instant::now() >= end => {
            return Err(retire_timeout().into());
        }
        Err(e) => return Err(e.into()),
    };
    if owner.lifecycle != Lifecycle::Ready {
        return Ok(false);
    }
    let state = match check_stats_once(ops, &owner, id, end, attempted)? {
        StatsStep::Resolved(done) => return Ok(done),
        StatsStep::State(state) => state,
    };
    let registration = match state {
        Registration::Absent => return Ok(true),
        Registration::Retiring(_) => return Ok(false),
        Registration::Active(registration) => registration,
    };
    // Never replay an unregister whose prior outcome was uncertain for this
    // target worktree, and never switch it to a replacement registration.
    if !attempted.insert(id.to_owned()) {
        return Err("daemon registration remained active after an uncertain unregister".into());
    }
    match ops.unregister(&owner, registration, end) {
        Ok(Ok(reply))
            if reply["failed"].as_bool() == Some(true)
                || reply["cleanupFailed"].as_bool() == Some(true) =>
        {
            Err("daemon cleanup failed".into())
        }
        Ok(Ok(_)) => {
            if !ops.held()? {
                return Ok(true);
            }
            let after = match ops.ping(end) {
                Ok(after) => after,
                Err(e) if absent(&e) || disconnected(&e) => return yield_or_timeout(ops, end),
                Err(e) if e.kind() == io::ErrorKind::TimedOut || Instant::now() >= end => {
                    return Err(retire_timeout().into());
                }
                Err(e) => return Err(e.into()),
            };
            if after.incarnation != owner.incarnation {
                return verify_successor_readonly(ops, &after, id, end, attempted);
            }
            if after.lifecycle != Lifecycle::Ready {
                return Ok(false);
            }
            match check_stats_once(ops, &after, id, end, attempted)? {
                StatsStep::Resolved(done) => Ok(done),
                StatsStep::State(Registration::Absent) => Ok(true),
                StatsStep::State(Registration::Retiring(_)) => Ok(false),
                StatsStep::State(Registration::Active(_)) => {
                    Err("daemon did not retire registration".into())
                }
            }
        }
        Ok(Err(Refusal::Busy | Refusal::NotRegistered)) => {
            match check_stats_once(ops, &owner, id, end, attempted)? {
                StatsStep::Resolved(done) => Ok(done),
                StatsStep::State(Registration::Absent) => Ok(true),
                StatsStep::State(Registration::Retiring(_)) => Ok(false),
                StatsStep::State(Registration::Active(_)) => {
                    Err("daemon refused request: Busy".into())
                }
            }
        }
        Ok(Err(Refusal::Unavailable)) => {
            match unavailable_stopping(ops, &owner, id, end, attempted)? {
                Some(done) => Ok(done),
                None => Err("daemon refused request: Unavailable".into()),
            }
        }
        Ok(Err(why)) => Err(format!("daemon refused request: {why:?}").into()),
        Err(e) if e.kind() == io::ErrorKind::TimedOut || Instant::now() >= end => {
            Err(retire_timeout().into())
        }
        Err(e) if disconnected(&e) => yield_or_timeout(ops, end),
        Err(e) => Err(e.into()),
    }
}

pub(super) fn retire_nonblocking(
    repo: &Repo,
    end: Instant,
    attempted: &mut BTreeSet<String>,
) -> Result<bool> {
    if stat(&repo.dir.join(LIFETIME))?.is_none() {
        return Ok(true);
    }
    let anchor = if repo.root.try_exists()? {
        &repo.root
    } else {
        repo.common().parent().ok_or("missing clone root")?
    };
    let scratch = Scratch::open_live(anchor)?;
    let mut ops = LiveRetireOps { repo, scratch };
    retire_nonblocking_with(&mut ops, &repo.id, end, attempted)
}
fn transitioning(stats: &Value, id: &str) -> bool {
    stats["roots"].as_array().into_iter().flatten().any(|r| {
        r["worktree"].as_str() == Some(id)
            && matches!(r["phase"].as_str(), Some("starting" | "retiring"))
    })
}

/// The owner left, or is leaving, instead of answering a request.
#[derive(Debug)]
pub(super) struct Left(String);
impl std::fmt::Display for Left {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Left {}

/// Whether a request to `p` failed because that owner left.
pub(crate) fn left(s: &Scratch, p: &Pong, e: &io::Error, end: Instant) -> bool {
    match e.kind() {
        // Another incarnation answers, or the same one answered nonsense.
        io::ErrorKind::InvalidData => {
            !socket::ping(s, end).is_ok_and(|now| now.incarnation == p.incarnation)
        }
        io::ErrorKind::BrokenPipe => true,
        _ => absent(e) || disconnected(e),
    }
}

fn ask(s: &Scratch, p: &Pong, op: &Request, end: Instant) -> Result<socket::Reply> {
    socket::call(s, p, op, end).map_err(|e| {
        if serving::cut_short(&e, end) {
            io::Error::from(io::ErrorKind::TimedOut).into()
        } else if left(s, p, &e, end) {
            Left(e.to_string()).into()
        } else {
            e.into()
        }
    })
}
fn refused(what: &str, why: Refusal) -> Box<dyn std::error::Error> {
    let text = format!("{what}: {why:?}");
    if why == Refusal::Full {
        serving::refused(why).into()
    } else if why == Refusal::Busy {
        serving::busy().into()
    } else if why == Refusal::Unavailable {
        Left(text).into()
    } else {
        text.into()
    }
}

/// 032-542: the order at the daemon decides between a start and a stop that
/// overlap. An owner that leaves before it served this start was stopped
/// first: look again and launch if none is left. One that this start launched
/// or registered at was stopped later: that stop wins, nothing is launched.
///
/// 032-1037: a first registration copies what the stable release proved, and
/// has looked at `copied` files so far. While that moves, the wait begins again.
pub(super) fn start(repo: &Repo, mut end: Instant, mut copied: Option<i64>) -> Result<Started> {
    let s = Scratch::ensure_live(&repo.root)?;
    let mut ours = false;
    loop {
        // A handoff can outlast the launcher's 30 s bound. A timed-out
        // *join* holds no lifetime lock. Re-observe within the 90 s budget.
        let owner = match launch::ensure_live_report(&s, end) {
            Ok(LiveLaunch::Starting { pid }) => return Ok(Started::Starting(pid)),
            Ok(LiveLaunch::Ready { owner, launched }) => {
                ours |= launched;
                owner
            }
            Err(e) if e.kind() == io::ErrorKind::TimedOut && Instant::now() < end => continue,
            Err(e) => return Err(e.into()),
        };
        match serve(repo, &s, &owner, &mut ours, end) {
            Ok(registration) => {
                let word = if ours { "spawned" } else { "alive" };
                return Ok(Started::Serving(word, registration));
            }
            Err(e) if e.is::<Left>() && !ours && Instant::now() < end => thread::sleep(POLL),
            Err(e) if timed_out(e.as_ref()) => {
                let now = repo.copied();
                if now == copied {
                    return Err(e);
                }
                copied = now;
                end = Instant::now() + WAIT;
            }
            Err(e) => return Err(e),
        }
    }
}
/// How long a start waits for a daemon in which nothing moves.
pub(super) const WAIT: Duration = Duration::from_secs(30);
/// Also of a daemon that was busy until the limit.
pub(super) fn timed_out(e: &(dyn std::error::Error + 'static)) -> bool {
    e.downcast_ref::<io::Error>()
        .is_some_and(|e| e.kind() == io::ErrorKind::TimedOut)
}

/// Register only after a validated inventory proves absence. A competing
/// registration may win in between. Join it, never replace its settings.
/// `ours` once this start's own registration is confirmed.
///
/// A daemon that cannot work on this worktree, as with settings that do not
/// load, takes the registration, records why and ends it. A second end for the
/// same reason is the answer (032-905): another try ends like that too.
fn serve(repo: &Repo, s: &Scratch, owner: &Pong, ours: &mut bool, end: Instant) -> Result<String> {
    let mut made = false;
    let mut ended = None;
    loop {
        let mut busy = false;
        let stats = serving::when_free(end, || ask(s, owner, &Request::Stats, end))?
            .map_err(|why| refused("daemon refused request", why))?;
        if !transitioning(&stats, &repo.id) {
            if let Some(registration) = launch::registration(&stats, &owner.incarnation, &repo.id)?
            {
                let request = Request::Status {
                    root: repo.root.clone(),
                    registration: registration.clone(),
                    files: false,
                };
                match ask(s, owner, &request, end)? {
                    Ok(_) => return Ok(registration),
                    Err(Refusal::Busy) => busy = true,
                    // Its engine ended since the last answer. The record says
                    // why, or the next turn registers again (032-916).
                    Err(Refusal::Unavailable | Refusal::NotRegistered) => (),
                    Err(why) => return Err(format!("status: {why:?}").into()),
                }
            } else {
                if made {
                    let why = failed_runner::stored(&repo.root);
                    if let Some(why) = why.clone().filter(|_| why == ended) {
                        return Err(why.into());
                    }
                    ended = why;
                }
                let request = Request::Register {
                    settings: crate::daemon::settings(&repo.root)?,
                    replace: None,
                };
                match ask(s, owner, &request, end)? {
                    Ok(_) => {
                        *ours = true;
                        made = true;
                        continue;
                    }
                    Err(Refusal::Busy) => busy = true,
                    Err(Refusal::Conflict) => (),
                    Err(why) => return Err(refused("register", why)),
                }
            }
        }
        if Instant::now() >= end {
            let slow = io::ErrorKind::TimedOut;
            return Err(if busy { serving::busy() } else { slow.into() }.into());
        }
        thread::sleep(POLL);
    }
}

/// The registration under which a daemon serves this root now. `None` is
/// proof: no owner answers here, it is not ready, or its inventory has no
/// active row of this root. Any other answer is asked again, and is an error
/// at the end. Asked under the mark lock, so for less than its other users
/// wait for it.
pub(super) fn registered(repo: &Repo) -> Result<Option<(Pong, String)>> {
    let s = match Scratch::open_live(&repo.root) {
        Err(_) if !held(repo)? => return Ok(None),
        s => s?,
    };
    let end = Instant::now() + SOCKET / 2;
    loop {
        match registered_once(repo, &s, end) {
            Err(e) if e.downcast_ref::<io::Error>().is_some_and(absent) => return Ok(None),
            Err(_) if Instant::now() + POLL < end => thread::sleep(POLL),
            answer => return answer,
        }
    }
}
fn registered_once(repo: &Repo, s: &Scratch, end: Instant) -> Result<Option<(Pong, String)>> {
    let owner = socket::ping_any(s, end)?;
    if owner.lifecycle != Lifecycle::Ready {
        return Ok(None);
    }
    let stats = ask(s, &owner, &Request::Stats, end)?
        .map_err(|why| refused("daemon refused request", why))?;
    match launch::target_state(&stats, &owner.incarnation, &repo.id)? {
        Target::Settled(Registration::Active(id)) => Ok(Some((owner, id))),
        _ => Ok(None),
    }
}

pub(super) fn try_guard(repo: &Repo, name: &str) -> Result<Option<fs::File>> {
    let path = repo.dir.join(name);
    if stat(&path)?.is_none() {
        return Ok(None);
    }
    let f = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(path)?;
    if !f.metadata()?.is_file() {
        return Err("invalid daemon lock".into());
    }
    f.try_lock().map_err(io::Error::from)?;
    Ok(Some(f))
}
pub(super) const LIFETIME: &str = "daemon-lifetime.lock";
pub(super) fn held(repo: &Repo) -> Result<bool> {
    match try_guard(repo, LIFETIME) {
        Ok(_) => Ok(false),
        Err(e)
            if e.downcast_ref::<io::Error>()
                .is_some_and(|e| e.kind() == io::ErrorKind::WouldBlock) =>
        {
            Ok(true)
        }
        Err(e) => Err(e),
    }
}

/// A start takes about 0.1 s. One that takes this long waits for a store that
/// another process holds, up to two minutes, and serves no worktree yet: the
/// stop ends it as a whole (032-592).
const STALLED: Duration = Duration::from_secs(1);

/// Where `stop_with`'s loop ended without an answer: its wait ran out.
#[derive(Debug)]
struct Lingering {
    pid: Option<i64>,
    pids: Vec<i64>,
    /// The last observation before acting was the target's own `starting`
    /// row: nothing was asked to stop.
    starting: bool,
}

pub(super) fn stop(repo: &Repo, all: bool, end: Instant) -> Result<bool> {
    if stat(&repo.dir.join(LIFETIME))?.is_none() {
        return Ok(false);
    }
    let anchor = if repo.root.try_exists()? {
        &repo.root
    } else {
        repo.common().parent().ok_or("missing clone root")?
    };
    let scratch = Scratch::open_live(anchor)?;
    let mut ops = LiveRetireOps { repo, scratch };
    let Lingering {
        pid,
        pids,
        starting,
    } = match stop_with(&mut ops, &repo.id, all, end, None)? {
        Ok(stopped) => return Ok(stopped),
        Err(lingering) => lingering,
    };
    if !held(repo)? {
        return Ok(true);
    }
    if starting {
        return Err(format!(
            "the daemon for {} was still registering it when the stop's wait ended; nothing was stopped",
            repo.root.display()
        )
        .into());
    }
    let which = pid.map_or_else(
        || super::stop::process::holders(&repo.dir.join(LIFETIME)),
        |p| format!(" (pid {p})"),
    );
    let left = pids
        .iter()
        .filter(|p| squeal_presence::host::pid_runs(**p))
        .map(|p| format!("; pid {p} still runs"))
        .collect::<String>();
    Err(format!(
        "the daemon for {}{which} still holds its lock{left}",
        repo.root.display()
    )
    .into())
}

/// One registration already past preflight. Never redirect, or resend.
pub(super) fn again(repo: &Repo, (owner, id): (Pong, String), end: Instant) -> Result<()> {
    let scratch = Scratch::open_live(&repo.root)?;
    let mut ops = LiveRetireOps { repo, scratch };
    let reply = ops
        .unregister(&owner, id.clone(), end)?
        .map_err(|why| format!("daemon refused request: {why:?}"))?;
    if reply["failed"].as_bool() == Some(true) || reply["cleanupFailed"].as_bool() == Some(true) {
        return Err("daemon cleanup failed".into());
    }
    let after = Some((owner.incarnation, id));
    stop_with(&mut ops, &repo.id, false, end, after)?.map_err(|_| "replacement still stopping")?;
    Ok(())
}

fn stats_of(ops: &mut impl RetireOps, owner: &Pong, end: Instant) -> Result<Value> {
    Ok(ops
        .stats(owner, end)?
        .map_err(|why| format!("daemon refused request: {why:?}"))?)
}

const SUCCEEDED: &str =
    "daemon refused request: Busy; a new registration for this checkout is starting";

/// The stop protocol against one clone: `Ok(Ok(stopped))` is an answer,
/// `Ok(Err(_))` means the wait ran out while the lifetime lock may be held.
fn stop_with(
    ops: &mut impl RetireOps,
    id: &str,
    all: bool,
    end: Instant,
    after: Option<(String, String)>,
) -> Result<std::result::Result<bool, Lingering>> {
    let (mut stopping, mut retired) = after.unzip();
    let mut pid = None;
    let mut pids = vec![];
    let mut stopped = stopping.is_some();
    let mut starting = false;
    // The clone whose own `starting` row or pending intent this stop waits
    // on (032-369). Until that resolves there, only that clone is the
    // target: another one, or none, is no answer.
    let mut watched: Option<String> = None;
    let mut stalled = Instant::now() + STALLED;
    // The registration that this daemon could not end yet: a session's start
    // still writes, for a second or more on a large store (032-604). Ask
    // again for this one, and never for one that came after it.
    let mut refused: Option<String> = None;
    loop {
        let owner = match ops.ping(end) {
            Ok(owner) => Some(owner),
            Err(e)
                if absent(&e)
                    || ((stopping.is_some() || refused.is_some())
                        && matches!(
                            e.kind(),
                            io::ErrorKind::ConnectionReset | io::ErrorKind::UnexpectedEof
                        ))
                    || Instant::now() >= end =>
            {
                None
            }
            Err(e) => return Err(e.into()),
        };
        if let Some(owner) = owner {
            if let Some(old) = &stopping
                && *old != owner.incarnation
            {
                return Ok(Ok(stopped));
            }
            if stopping.is_none()
                && let Some(pinned) = &watched
                && *pinned != owner.incarnation
            {
                return Err(
                    "the clone daemon was replaced while this checkout's registration was starting; nothing was stopped"
                        .into(),
                );
            }
            if owner.lifecycle == Lifecycle::Stopping {
                stopping = Some(owner.incarnation);
                stopped = true;
            } else if owner.lifecycle == Lifecycle::Ready && stopping.is_none() {
                let stats = match stats_of(ops, &owner, end) {
                    // It leaves meanwhile. The next ping tells.
                    Err(_) if refused.is_some() && Instant::now() < end => {
                        thread::sleep(POLL);
                        continue;
                    }
                    stats => stats?,
                };
                let state = if all {
                    Target::Settled(Registration::Absent)
                } else {
                    launch::target_state(&stats, &owner.incarnation, id)?
                };
                if let Some(old) = &refused {
                    match &state {
                        Target::Settled(Registration::Absent) => return Ok(Ok(true)),
                        Target::Settled(Registration::Active(now)) if now != old => {
                            return Err(SUCCEEDED.into());
                        }
                        Target::Starting => return Err(SUCCEEDED.into()),
                        Target::Settled(_) => (),
                    }
                }
                // 032-369: the target's own row is still being registered
                // (a Register or a startup intent holds it). Not absent and
                // nothing to unregister yet: observe again, same deadline.
                starting = state == Target::Starting;
                if starting {
                    watched.get_or_insert_with(|| owner.incarnation.clone());
                }
                let Target::Settled(state) = state else {
                    if Instant::now() >= end {
                        break;
                    }
                    thread::sleep(POLL);
                    continue;
                };
                if !all && let Registration::Retiring(old) = state {
                    retired = Some(old);
                    stopped = true;
                    stopping = Some(owner.incarnation);
                } else {
                    let reg = match state {
                        Registration::Active(r) => Some(r),
                        _ => None,
                    };
                    pid = stats["pid"].as_i64();
                    for r in stats["roots"].as_array().into_iter().flatten() {
                        if all || r["worktree"].as_str() == Some(id) {
                            pids.extend(
                                r["hostPids"]
                                    .as_array()
                                    .into_iter()
                                    .flatten()
                                    .filter_map(Value::as_i64),
                            );
                        }
                    }
                    let reply = if all {
                        ops.shutdown(&owner, end)
                    } else if let Some(registration) = &reg {
                        ops.unregister(&owner, registration.clone(), end)
                    } else {
                        return Ok(Ok(false));
                    };
                    // A timeout after sending the command has an unknown outcome.
                    // Do not resend. Inspect the lifetime lock and the captured pids.
                    match reply {
                        Ok(Ok(reply))
                            if reply["failed"].as_bool() == Some(true)
                                || reply["cleanupFailed"].as_bool() == Some(true) =>
                        {
                            return Err("daemon cleanup failed".into());
                        }
                        Ok(Ok(_)) => {
                            retired = reg;
                            stopped = true;
                            stopping = Some(owner.incarnation);
                        }
                        Ok(Err(Refusal::Busy | Refusal::NotRegistered)) if !all => {
                            // A concurrent stop or dead-lease sweep may already be retiring
                            // this registration between Stats and Unregister. Re-observe.
                            let now = stats_of(ops, &owner, end)?;
                            match launch::target_state(&now, &owner.incarnation, id)? {
                                Target::Settled(Registration::Retiring(old)) => {
                                    retired = Some(old);
                                    stopped = true;
                                    stopping = Some(owner.incarnation);
                                }
                                Target::Settled(Registration::Absent) => return Ok(Ok(stopped)),
                                Target::Settled(Registration::Active(now)) => {
                                    if Some(&now) != reg.as_ref() {
                                        return Err(SUCCEEDED.into());
                                    }
                                    refused = reg;
                                }
                                // Our target is gone and a successor is being
                                // registered. Never adopt it, never report it
                                // absent (that would record a stop it ignores).
                                Target::Starting => {
                                    return Err(SUCCEEDED.into());
                                }
                            }
                        }
                        // It ends as a whole. The next ping tells.
                        Ok(Err(Refusal::Unavailable)) if refused.is_some() => (),
                        Ok(Err(why)) => {
                            return Err(format!("daemon refused request: {why:?}").into());
                        }
                        Err(_) if Instant::now() >= end => break,
                        Err(e) => return Err(e.into()),
                    }
                }
            } else if owner.lifecycle == Lifecycle::Starting
                && stopping.is_none()
                && Instant::now() >= stalled
            {
                match ops.abandon(&owner, end) {
                    Ok(Ok(_)) => {
                        stopped = true;
                        stopping = Some(owner.incarnation);
                    }
                    // It serves by now, left, or is from before 032-592. The
                    // next look decides, and a served worktree is unregistered.
                    _ => stalled = Instant::now() + STALLED,
                }
            } else if owner.lifecycle == Lifecycle::Ready
                && !all
                && let Ok(stats) = stats_of(ops, &owner, end)
                && let Ok(Target::Settled(row)) =
                    launch::target_state(&stats, &owner.incarnation, id)
            {
                // A stopping registry refuses Stats. An accepting one may
                // have only History bindings, invisible in roots. As with a
                // new clone, leave any successor for the mark's winner check.
                match row {
                    Registration::Absent => return Ok(Ok(true)),
                    Registration::Active(now) if retired.as_ref().is_some_and(|r| *r != now) => {
                        return Ok(Ok(true));
                    }
                    _ => (),
                }
            }
        } else if !ops.held()? {
            if stopping.is_none() && watched.is_some() {
                return Err(
                    "the clone daemon exited while this checkout's registration was starting; nothing was stopped"
                        .into(),
                );
            }
            return Ok(Ok(stopped || refused.is_some()));
        }
        if Instant::now() >= end {
            break;
        }
        thread::sleep(POLL);
    }
    Ok(Err(Lingering {
        pid,
        pids,
        starting,
    }))
}

#[cfg(test)]
#[path = "native_limit_tests.rs"]
mod limit_tests;
#[cfg(test)]
#[path = "native_stop_tests.rs"]
mod stop_tests;

#[cfg(test)]
mod retire_tests {
    use super::*;
    use squeal_json::object;
    use std::{collections::VecDeque, time::Duration};

    const SERVER: &str = "0123456789abcdef0123456789abcdef";
    const WT: &str = "0123456789abcdef";
    const OTHER: &str = "fedcba9876543210";
    const REG1: &str = "11111111111111111111111111111111";
    const REG2: &str = "22222222222222222222222222222222";

    fn pong(lifecycle: Lifecycle) -> Pong {
        Pong {
            version: "0.1.812".into(),
            clone_id: "0123456789abcdef".into(),
            incarnation: SERVER.into(),
            lifecycle,
        }
    }

    fn stats_with(roots: Vec<Value>) -> Value {
        object! { "server" => SERVER, "roots" => Value::Array(roots) }
    }

    fn active_stats() -> Value {
        stats_with(vec![
            object! { "worktree" => WT, "phase" => "active", "registration" => REG1 },
            object! { "worktree" => OTHER, "phase" => "active", "registration" => REG2 },
        ])
    }

    fn retiring_stats() -> Value {
        stats_with(vec![
            object! { "worktree" => WT, "phase" => "retiring", "registration" => REG1 },
            object! { "worktree" => OTHER, "phase" => "active", "registration" => REG2 },
        ])
    }

    fn absent_stats() -> Value {
        stats_with(vec![
            object! { "worktree" => OTHER, "phase" => "active", "registration" => REG2 },
        ])
    }

    struct Scripted {
        pings: VecDeque<io::Result<Pong>>,
        stats: VecDeque<io::Result<std::result::Result<Value, Refusal>>>,
        unregisters: VecDeque<io::Result<std::result::Result<Value, Refusal>>>,
        unregister_calls: usize,
        held: bool,
    }

    impl Scripted {
        fn new(held: bool) -> Self {
            Self {
                pings: VecDeque::new(),
                stats: VecDeque::new(),
                unregisters: VecDeque::new(),
                unregister_calls: 0,
                held,
            }
        }
    }

    impl RetireOps for Scripted {
        fn ping(&mut self, _: Instant) -> io::Result<Pong> {
            self.pings.pop_front().expect("unexpected ping")
        }
        fn stats(
            &mut self,
            _: &Pong,
            _: Instant,
        ) -> io::Result<std::result::Result<Value, Refusal>> {
            self.stats.pop_front().expect("unexpected stats")
        }
        fn unregister(
            &mut self,
            _: &Pong,
            _: String,
            _: Instant,
        ) -> io::Result<std::result::Result<Value, Refusal>> {
            self.unregister_calls += 1;
            self.unregisters.pop_front().expect("unexpected unregister")
        }
        fn shutdown(
            &mut self,
            _: &Pong,
            _: Instant,
        ) -> io::Result<std::result::Result<Value, Refusal>> {
            panic!("unexpected shutdown")
        }
        fn abandon(
            &mut self,
            _: &Pong,
            _: Instant,
        ) -> io::Result<std::result::Result<Value, Refusal>> {
            panic!("unexpected end of a start")
        }
        fn held(&mut self) -> Result<bool> {
            Ok(self.held)
        }
    }

    #[test]
    fn schedule_a_retiring_stats_returns_false_without_unregister() {
        let mut ops = Scripted::new(true);
        let mut attempted = BTreeSet::new();
        ops.pings.push_back(Ok(pong(Lifecycle::Ready)));
        ops.stats.push_back(Ok(Ok(retiring_stats())));
        let retired = retire_nonblocking_with(
            &mut ops,
            WT,
            Instant::now() + Duration::from_secs(5),
            &mut attempted,
        )
        .unwrap();
        assert!(!retired);
        assert_eq!(ops.unregister_calls, 0);
    }

    #[test]
    fn schedule_b_busy_then_retiring_returns_false_without_retry() {
        let mut ops = Scripted::new(true);
        let mut attempted = BTreeSet::new();
        ops.pings.push_back(Ok(pong(Lifecycle::Ready)));
        ops.stats.push_back(Ok(Ok(active_stats())));
        ops.unregisters.push_back(Ok(Err(Refusal::Busy)));
        ops.stats.push_back(Ok(Ok(retiring_stats())));
        let retired = retire_nonblocking_with(
            &mut ops,
            WT,
            Instant::now() + Duration::from_secs(5),
            &mut attempted,
        )
        .unwrap();
        assert!(!retired);
        assert_eq!(ops.unregister_calls, 1);
    }

    #[test]
    fn busy_then_still_active_errors_without_replaying_unregister() {
        let mut ops = Scripted::new(true);
        let mut attempted = BTreeSet::new();
        ops.pings.push_back(Ok(pong(Lifecycle::Ready)));
        ops.stats.push_back(Ok(Ok(active_stats())));
        ops.unregisters.push_back(Ok(Err(Refusal::Busy)));
        ops.stats.push_back(Ok(Ok(active_stats())));
        let err = retire_nonblocking_with(
            &mut ops,
            WT,
            Instant::now() + Duration::from_secs(5),
            &mut attempted,
        )
        .unwrap_err();
        assert!(err.to_string().contains("Busy"), "{err}");
        assert_eq!(ops.unregister_calls, 1);
    }

    #[test]
    fn not_registered_then_absent_returns_true() {
        let mut ops = Scripted::new(true);
        let mut attempted = BTreeSet::new();
        ops.pings.push_back(Ok(pong(Lifecycle::Ready)));
        ops.stats.push_back(Ok(Ok(active_stats())));
        ops.unregisters.push_back(Ok(Err(Refusal::NotRegistered)));
        ops.stats.push_back(Ok(Ok(absent_stats())));
        let retired = retire_nonblocking_with(
            &mut ops,
            WT,
            Instant::now() + Duration::from_secs(5),
            &mut attempted,
        )
        .unwrap();
        assert!(retired);
        assert_eq!(ops.unregister_calls, 1);
    }

    #[test]
    fn unregister_ok_confirms_absent_or_yields_on_stopping() {
        let mut sibling = Scripted::new(true);
        let mut attempted = BTreeSet::new();
        sibling.pings.push_back(Ok(pong(Lifecycle::Ready)));
        sibling.stats.push_back(Ok(Ok(active_stats())));
        sibling.unregisters.push_back(Ok(Ok(object! {})));
        sibling.pings.push_back(Ok(pong(Lifecycle::Ready)));
        sibling.stats.push_back(Ok(Ok(absent_stats())));
        assert!(
            retire_nonblocking_with(
                &mut sibling,
                WT,
                Instant::now() + Duration::from_secs(5),
                &mut attempted,
            )
            .unwrap()
        );

        let mut last = Scripted::new(true);
        let mut attempted = BTreeSet::new();
        last.pings.push_back(Ok(pong(Lifecycle::Ready)));
        last.stats.push_back(Ok(Ok(active_stats())));
        last.unregisters.push_back(Ok(Ok(object! {})));
        last.pings.push_back(Ok(pong(Lifecycle::Stopping)));
        assert!(
            !retire_nonblocking_with(
                &mut last,
                WT,
                Instant::now() + Duration::from_secs(5),
                &mut attempted,
            )
            .unwrap()
        );
    }

    #[test]
    fn deadline_expiry_returns_typed_timeout_never_lock_diagnostic() {
        let mut ops = Scripted::new(true);
        let mut attempted = BTreeSet::new();
        ops.pings.push_back(Ok(pong(Lifecycle::Ready)));
        ops.stats.push_back(Ok(Ok(active_stats())));
        ops.unregisters
            .push_back(Err(io::Error::from(io::ErrorKind::TimedOut)));
        let err = retire_nonblocking_with(
            &mut ops,
            WT,
            Instant::now() + Duration::from_secs(5),
            &mut attempted,
        )
        .unwrap_err();
        let io_err = err
            .downcast_ref::<io::Error>()
            .expect("expected typed io::Error");
        assert_eq!(io_err.kind(), io::ErrorKind::TimedOut);
        assert!(!err.to_string().contains("still holds its lock"), "{err}");
    }

    #[test]
    fn disconnect_before_deadline_yields_while_held_and_never_replays_same_active_registration() {
        let mut ops = Scripted::new(true);
        let mut attempted = BTreeSet::new();
        ops.pings.push_back(Ok(pong(Lifecycle::Ready)));
        ops.stats.push_back(Ok(Ok(active_stats())));
        ops.unregisters
            .push_back(Err(io::Error::from(io::ErrorKind::UnexpectedEof)));
        assert!(
            !retire_nonblocking_with(
                &mut ops,
                WT,
                Instant::now() + Duration::from_secs(5),
                &mut attempted,
            )
            .unwrap()
        );
        assert_eq!(ops.unregister_calls, 1);

        // Next sweep iteration: if the target is still active (even under a
        // replacement registration), error immediately without replaying.
        ops.pings.push_back(Ok(pong(Lifecycle::Ready)));
        ops.stats.push_back(Ok(Ok(active_stats())));
        let err = retire_nonblocking_with(
            &mut ops,
            WT,
            Instant::now() + Duration::from_secs(5),
            &mut attempted,
        )
        .unwrap_err();
        assert!(err.to_string().contains("uncertain unregister"), "{err}");
        assert_eq!(ops.unregister_calls, 1);

        let replacement = stats_with(vec![
            object! { "worktree" => WT, "phase" => "active", "registration" => "33333333333333333333333333333333" },
            object! { "worktree" => OTHER, "phase" => "active", "registration" => REG2 },
        ]);
        ops.pings.push_back(Ok(pong(Lifecycle::Ready)));
        ops.stats.push_back(Ok(Ok(replacement)));
        let err = retire_nonblocking_with(
            &mut ops,
            WT,
            Instant::now() + Duration::from_secs(5),
            &mut attempted,
        )
        .unwrap_err();
        assert!(err.to_string().contains("uncertain unregister"), "{err}");
        assert_eq!(ops.unregister_calls, 1);

        // If instead the peer transitioned to retiring and then absent, observe
        // completion cleanly without sending another unregister.
        ops.pings.push_back(Ok(pong(Lifecycle::Ready)));
        ops.stats.push_back(Ok(Ok(retiring_stats())));
        assert!(
            !retire_nonblocking_with(
                &mut ops,
                WT,
                Instant::now() + Duration::from_secs(5),
                &mut attempted,
            )
            .unwrap()
        );
        ops.pings.push_back(Ok(pong(Lifecycle::Ready)));
        ops.stats.push_back(Ok(Ok(absent_stats())));
        assert!(
            retire_nonblocking_with(
                &mut ops,
                WT,
                Instant::now() + Duration::from_secs(5),
                &mut attempted,
            )
            .unwrap()
        );
        assert_eq!(ops.unregister_calls, 1);

        let mut free = Scripted::new(false);
        let mut free_attempted = BTreeSet::new();
        free.pings.push_back(Ok(pong(Lifecycle::Ready)));
        free.stats.push_back(Ok(Ok(active_stats())));
        free.unregisters
            .push_back(Err(io::Error::from(io::ErrorKind::UnexpectedEof)));
        assert!(
            retire_nonblocking_with(
                &mut free,
                WT,
                Instant::now() + Duration::from_secs(5),
                &mut free_attempted,
            )
            .unwrap()
        );
    }

    #[test]
    fn unavailable_from_stopping_greeting_yields_without_replay() {
        // Busy recheck Stats sees Stopping greeting -> Refusal::Unavailable -> re-ping Stopping.
        let mut recheck = Scripted::new(true);
        let mut attempted = BTreeSet::new();
        recheck.pings.push_back(Ok(pong(Lifecycle::Ready)));
        recheck.stats.push_back(Ok(Ok(active_stats())));
        recheck.unregisters.push_back(Ok(Err(Refusal::Busy)));
        recheck.stats.push_back(Ok(Err(Refusal::Unavailable)));
        recheck.pings.push_back(Ok(pong(Lifecycle::Stopping)));
        assert!(
            !retire_nonblocking_with(
                &mut recheck,
                WT,
                Instant::now() + Duration::from_secs(5),
                &mut attempted,
            )
            .unwrap()
        );
        assert_eq!(recheck.unregister_calls, 1);

        // Unregister sees Stopping greeting -> Refusal::Unavailable -> re-ping Stopping.
        let mut unreg = Scripted::new(true);
        let mut attempted = BTreeSet::new();
        unreg.pings.push_back(Ok(pong(Lifecycle::Ready)));
        unreg.stats.push_back(Ok(Ok(active_stats())));
        unreg.unregisters.push_back(Ok(Err(Refusal::Unavailable)));
        unreg.pings.push_back(Ok(pong(Lifecycle::Stopping)));
        assert!(
            !retire_nonblocking_with(
                &mut unreg,
                WT,
                Instant::now() + Duration::from_secs(5),
                &mut attempted,
            )
            .unwrap()
        );
        assert_eq!(unreg.unregister_calls, 1);

        // Initial Stats sees Stopping greeting -> Refusal::Unavailable -> re-ping Stopping.
        let mut initial = Scripted::new(true);
        let mut attempted = BTreeSet::new();
        initial.pings.push_back(Ok(pong(Lifecycle::Ready)));
        initial.stats.push_back(Ok(Err(Refusal::Unavailable)));
        initial.pings.push_back(Ok(pong(Lifecycle::Stopping)));
        assert!(
            !retire_nonblocking_with(
                &mut initial,
                WT,
                Instant::now() + Duration::from_secs(5),
                &mut attempted,
            )
            .unwrap()
        );
        assert_eq!(initial.unregister_calls, 0);
    }

    #[test]
    fn genuine_ready_unavailable_errors_without_replay() {
        let mut ops = Scripted::new(true);
        let mut attempted = BTreeSet::new();
        ops.pings.push_back(Ok(pong(Lifecycle::Ready)));
        ops.stats.push_back(Ok(Ok(active_stats())));
        ops.unregisters.push_back(Ok(Err(Refusal::Unavailable)));
        ops.pings.push_back(Ok(pong(Lifecycle::Ready)));
        let err = retire_nonblocking_with(
            &mut ops,
            WT,
            Instant::now() + Duration::from_secs(5),
            &mut attempted,
        )
        .unwrap_err();
        assert!(err.to_string().contains("Unavailable"), "{err}");
        assert_eq!(ops.unregister_calls, 1);
    }

    #[test]
    fn absent_socket_while_lifetime_held_yields_and_only_retires_when_unlocked() {
        let mut held = Scripted::new(true);
        let mut attempted = BTreeSet::new();
        held.pings
            .push_back(Err(io::Error::from(io::ErrorKind::NotFound)));
        assert!(
            !retire_nonblocking_with(
                &mut held,
                WT,
                Instant::now() + Duration::from_secs(5),
                &mut attempted,
            )
            .unwrap()
        );

        let mut unlocked = Scripted::new(false);
        unlocked
            .pings
            .push_back(Err(io::Error::from(io::ErrorKind::ConnectionRefused)));
        assert!(
            retire_nonblocking_with(
                &mut unlocked,
                WT,
                Instant::now() + Duration::from_secs(5),
                &mut attempted,
            )
            .unwrap()
        );
    }

    #[test]
    fn successor_incarnation_verifies_readonly_and_fails_closed_if_active() {
        const NEXT_SERVER: &str = "abcdef0123456789abcdef0123456789";
        let successor = Pong {
            version: "0.1.812".into(),
            clone_id: "0123456789abcdef".into(),
            incarnation: NEXT_SERVER.into(),
            lifecycle: Lifecycle::Ready,
        };
        let next_active = object! {
            "server" => NEXT_SERVER,
            "roots" => Value::Array(vec![
                object! { "worktree" => WT, "phase" => "active", "registration" => REG1 },
            ]),
        };
        let next_absent = object! {
            "server" => NEXT_SERVER,
            "roots" => Value::Array(vec![
                object! { "worktree" => OTHER, "phase" => "active", "registration" => REG2 },
            ]),
        };

        // Unavailable re-ping hits successor with active target -> fail closed, 0 unregisters.
        let mut ops = Scripted::new(true);
        let mut attempted = BTreeSet::new();
        ops.pings.push_back(Ok(pong(Lifecycle::Ready)));
        ops.stats.push_back(Ok(Err(Refusal::Unavailable)));
        ops.pings.push_back(Ok(successor.clone()));
        ops.stats.push_back(Ok(Ok(next_active.clone())));
        let err = retire_nonblocking_with(
            &mut ops,
            WT,
            Instant::now() + Duration::from_secs(5),
            &mut attempted,
        )
        .unwrap_err();
        assert!(err.to_string().contains("successor daemon"), "{err}");
        assert_eq!(ops.unregister_calls, 0);

        // Post-unregister re-ping hits successor with active target -> fail closed, 1 unregister.
        let mut after_ok = Scripted::new(true);
        let mut attempted = BTreeSet::new();
        after_ok.pings.push_back(Ok(pong(Lifecycle::Ready)));
        after_ok.stats.push_back(Ok(Ok(active_stats())));
        after_ok.unregisters.push_back(Ok(Ok(object! {})));
        after_ok.pings.push_back(Ok(successor.clone()));
        after_ok.stats.push_back(Ok(Ok(next_active)));
        let err = retire_nonblocking_with(
            &mut after_ok,
            WT,
            Instant::now() + Duration::from_secs(5),
            &mut attempted,
        )
        .unwrap_err();
        assert!(err.to_string().contains("successor daemon"), "{err}");
        assert_eq!(after_ok.unregister_calls, 1);

        // Successor starting on first re-ping, then Ready with active target on
        // next iteration -> must yield first, then fail closed with 0 unregisters.
        let mut starting = Scripted::new(true);
        let mut attempted = BTreeSet::new();
        let successor_starting = Pong {
            lifecycle: Lifecycle::Starting,
            ..successor.clone()
        };
        starting.pings.push_back(Ok(pong(Lifecycle::Ready)));
        starting.stats.push_back(Ok(Err(Refusal::Unavailable)));
        starting.pings.push_back(Ok(successor_starting));
        assert!(
            !retire_nonblocking_with(
                &mut starting,
                WT,
                Instant::now() + Duration::from_secs(5),
                &mut attempted,
            )
            .unwrap()
        );
        starting.pings.push_back(Ok(successor.clone()));
        starting.stats.push_back(Ok(Ok(object! {
            "server" => NEXT_SERVER,
            "roots" => Value::Array(vec![
                object! { "worktree" => WT, "phase" => "active", "registration" => REG1 },
            ]),
        })));
        let err = retire_nonblocking_with(
            &mut starting,
            WT,
            Instant::now() + Duration::from_secs(5),
            &mut attempted,
        )
        .unwrap_err();
        assert!(err.to_string().contains("uncertain unregister"), "{err}");
        assert_eq!(starting.unregister_calls, 0);

        // Successor with target absent proves retirement cleanly.
        let mut clean = Scripted::new(true);
        let mut attempted = BTreeSet::new();
        clean.pings.push_back(Ok(pong(Lifecycle::Ready)));
        clean.stats.push_back(Ok(Err(Refusal::Unavailable)));
        clean.pings.push_back(Ok(successor));
        clean.stats.push_back(Ok(Ok(next_absent)));
        assert!(
            retire_nonblocking_with(
                &mut clean,
                WT,
                Instant::now() + Duration::from_secs(5),
                &mut attempted,
            )
            .unwrap()
        );
        assert_eq!(clean.unregister_calls, 0);
    }
}
