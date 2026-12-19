//! Clone protocol: every action is fenced by the greeting, and every
//! worktree action by its registration. Only remove asks the clone to exit.
use super::{Instant, POLL, Repo, Result, SOCKET, absent, stat};
use squeal_daemon::{
    launch::{self, LiveLaunch, Registration},
    scratch::Scratch,
    socket::{self, Lifecycle, Pong, Refusal, Request},
};
use squeal_json::Value;
use std::{fs, io, os::unix::fs::OpenOptionsExt, thread};

pub(super) enum Started {
    Serving(&'static str),
    Starting(u32),
}
fn call(s: &Scratch, p: &Pong, op: Request, end: Instant) -> Result<Value> {
    Ok(socket::call(s, p, &op, end)?.map_err(|why| format!("daemon refused request: {why:?}"))?)
}
fn inventory(s: &Scratch, p: &Pong, id: &str, end: Instant) -> Result<(Value, Option<String>)> {
    let stats = call(s, p, Request::Stats, end)?;
    let registration = launch::registration(&stats, &p.incarnation, id)?;
    Ok((stats, registration))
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
    fn held(&mut self) -> Result<bool>;
}

struct LiveRetireOps<'a> {
    repo: &'a Repo,
    scratch: Scratch,
}

impl RetireOps for LiveRetireOps<'_> {
    fn ping(&mut self, end: Instant) -> io::Result<Pong> {
        socket::ping(&self.scratch, end.min(Instant::now() + SOCKET))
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

fn check_stats_once(
    ops: &mut impl RetireOps,
    owner: &Pong,
    id: &str,
    end: Instant,
) -> Result<Option<Registration>> {
    match ops.stats(owner, end) {
        Ok(Ok(stats)) => Ok(Some(launch::registration_state(
            &stats,
            &owner.incarnation,
            id,
        )?)),
        Ok(Err(why)) => Err(format!("daemon refused request: {why:?}").into()),
        Err(e) if e.kind() == io::ErrorKind::TimedOut || Instant::now() >= end => {
            Err(retire_timeout().into())
        }
        Err(e) if disconnected(&e) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Non-waiting retirement step for dead commit-checkout sweeps held under
/// `checkouts.lock`. Returns `Ok(true)` once the registration is proven absent
/// (safe to remove the dead checkout immediately), `Ok(false)` when retirement
/// is in progress so the caller MUST drop `checkouts.lock` before waiting and
/// re-observing, or a typed `io::ErrorKind::TimedOut` when `end` expires.
/// Never sleeps under `checkouts.lock` and never replays an uncertain unregister.
fn retire_nonblocking_with(ops: &mut impl RetireOps, id: &str, end: Instant) -> Result<bool> {
    if Instant::now() >= end {
        return Err(retire_timeout().into());
    }
    let owner = match ops.ping(end) {
        Ok(owner) => owner,
        Err(e) if absent(&e) => return Ok(true),
        Err(e) if e.kind() == io::ErrorKind::TimedOut || Instant::now() >= end => {
            return Err(retire_timeout().into());
        }
        Err(e) if disconnected(&e) => return Ok(!ops.held()?),
        Err(e) => return Err(e.into()),
    };
    if owner.lifecycle != Lifecycle::Ready {
        return Ok(false);
    }
    let Some(state) = check_stats_once(ops, &owner, id, end)? else {
        return Ok(!ops.held()?);
    };
    let registration = match state {
        Registration::Absent => return Ok(true),
        Registration::Retiring(_) => return Ok(false),
        Registration::Active(registration) => registration,
    };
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
                Err(e) if absent(&e) => return Ok(true),
                Err(e) if e.kind() == io::ErrorKind::TimedOut || Instant::now() >= end => {
                    return Err(retire_timeout().into());
                }
                Err(e) if disconnected(&e) => return Ok(!ops.held()?),
                Err(e) => return Err(e.into()),
            };
            if after.incarnation != owner.incarnation {
                return Ok(true);
            }
            if after.lifecycle != Lifecycle::Ready {
                return Ok(false);
            }
            let Some(now) = check_stats_once(ops, &after, id, end)? else {
                return Ok(!ops.held()?);
            };
            match now {
                Registration::Absent => Ok(true),
                Registration::Retiring(_) => Ok(false),
                Registration::Active(_) => Err("daemon did not retire registration".into()),
            }
        }
        Ok(Err(Refusal::Busy | Refusal::NotRegistered)) => {
            let Some(now) = check_stats_once(ops, &owner, id, end)? else {
                return Ok(!ops.held()?);
            };
            match now {
                Registration::Absent => Ok(true),
                Registration::Retiring(_) => Ok(false),
                Registration::Active(_) => Err("daemon refused request: Busy".into()),
            }
        }
        Ok(Err(why)) => Err(format!("daemon refused request: {why:?}").into()),
        Err(e) if e.kind() == io::ErrorKind::TimedOut || Instant::now() >= end => {
            Err(retire_timeout().into())
        }
        Err(e) if disconnected(&e) => Ok(!ops.held()?),
        Err(e) => Err(e.into()),
    }
}

pub(super) fn retire_nonblocking(repo: &Repo, end: Instant) -> Result<bool> {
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
    retire_nonblocking_with(&mut ops, &repo.id, end)
}
fn transitioning(stats: &Value, id: &str) -> bool {
    stats["roots"].as_array().into_iter().flatten().any(|r| {
        r["worktree"].as_str() == Some(id)
            && matches!(r["phase"].as_str(), Some("starting" | "retiring"))
    })
}

pub(super) fn start(repo: &Repo, end: Instant) -> Result<Started> {
    let s = Scratch::ensure_live(&repo.root)?;
    // A handoff can outlast the launcher's 30 s bound. A timed-out
    // *join* holds no lifetime lock. Re-observe within the 90 s budget.
    let (owner, launched) = loop {
        match launch::ensure_live_report(&s, end) {
            Ok(LiveLaunch::Starting { pid }) => return Ok(Started::Starting(pid)),
            Ok(LiveLaunch::Ready { owner, launched }) => break (owner, launched),
            Err(e) if e.kind() == io::ErrorKind::TimedOut && Instant::now() < end => continue,
            Err(e) => return Err(e.into()),
        }
    };
    // Register only after a validated inventory proves absence. A competing
    // registration may win in between. Join it, never replace its settings.
    let mut created = false;
    loop {
        let stats = call(&s, &owner, Request::Stats, end)?;
        if !transitioning(&stats, &repo.id) {
            if let Some(registration) = launch::registration(&stats, &owner.incarnation, &repo.id)?
            {
                let request = Request::Status {
                    root: repo.root.clone(),
                    registration,
                    files: false,
                };
                match socket::call(&s, &owner, &request, end)? {
                    Ok(_) => {
                        return Ok(Started::Serving(if launched || created {
                            "spawned"
                        } else {
                            "alive"
                        }));
                    }
                    Err(Refusal::Busy | Refusal::Unavailable) => (),
                    Err(why) => return Err(format!("status: {why:?}").into()),
                }
            } else {
                let settings = crate::daemon::settings(&repo.root)?;
                match socket::call(
                    &s,
                    &owner,
                    &Request::Register {
                        settings,
                        replace: None,
                    },
                    end,
                )? {
                    Ok(_) => {
                        created = true;
                        continue;
                    }
                    Err(Refusal::Conflict | Refusal::Busy) => (),
                    Err(why) => return Err(format!("register: {why:?}").into()),
                }
            }
        }
        if Instant::now() >= end {
            return Err(io::Error::from(io::ErrorKind::TimedOut).into());
        }
        thread::sleep(POLL);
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

pub(super) fn stop(repo: &Repo, all: bool, end: Instant) -> Result<bool> {
    if stat(&repo.dir.join(LIFETIME))?.is_none() {
        return Ok(false);
    }
    let anchor = if repo.root.try_exists()? {
        &repo.root
    } else {
        repo.common().parent().ok_or("missing clone root")?
    };
    let s = Scratch::open_live(anchor)?;
    let mut stopping = None;
    let mut pid = None;
    let mut pids = vec![];
    let mut stopped = false;
    loop {
        let owner = match socket::ping(&s, end.min(Instant::now() + SOCKET)) {
            Ok(owner) => Some(owner),
            Err(e)
                if absent(&e)
                    || (stopping.is_some()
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
                return Ok(stopped);
            }
            if owner.lifecycle == Lifecycle::Stopping {
                stopping = Some(owner.incarnation);
                stopped = true;
            } else if owner.lifecycle == Lifecycle::Ready && stopping.is_none() {
                let stats = call(&s, &owner, Request::Stats, end)?;
                let state = if all {
                    Registration::Absent
                } else {
                    launch::registration_state(&stats, &owner.incarnation, &repo.id)?
                };
                if !all && matches!(state, Registration::Retiring(_)) {
                    stopped = true;
                    stopping = Some(owner.incarnation);
                } else {
                    let reg = match state {
                        Registration::Active(r) => Some(r),
                        _ => None,
                    };
                    pid = stats["pid"].as_i64();
                    for r in stats["roots"].as_array().into_iter().flatten() {
                        if all || r["worktree"].as_str() == Some(&repo.id) {
                            pids.extend(
                                r["hostPids"]
                                    .as_array()
                                    .into_iter()
                                    .flatten()
                                    .filter_map(Value::as_i64),
                            );
                        }
                    }
                    let op = if all {
                        Request::Shutdown
                    } else if let Some(registration) = reg {
                        Request::Unregister {
                            root: repo.root.clone(),
                            registration,
                        }
                    } else {
                        return Ok(false);
                    };
                    // A timeout after sending the command has an unknown outcome.
                    // Do not resend. Inspect the lifetime lock and the captured pids.
                    match socket::call(&s, &owner, &op, end) {
                        Ok(Ok(reply))
                            if reply["failed"].as_bool() == Some(true)
                                || reply["cleanupFailed"].as_bool() == Some(true) =>
                        {
                            return Err("daemon cleanup failed".into());
                        }
                        Ok(Ok(_)) => {
                            stopped = true;
                            stopping = Some(owner.incarnation);
                        }
                        Ok(Err(Refusal::Busy | Refusal::NotRegistered)) if !all => {
                            // A concurrent stop or dead-lease sweep may already be retiring
                            // this registration between Stats and Unregister. Re-observe.
                            let now = call(&s, &owner, Request::Stats, end)?;
                            match launch::registration_state(&now, &owner.incarnation, &repo.id)? {
                                Registration::Retiring(_) => {
                                    stopped = true;
                                    stopping = Some(owner.incarnation);
                                }
                                Registration::Absent => return Ok(stopped),
                                Registration::Active(_) => {
                                    return Err("daemon refused request: Busy".into());
                                }
                            }
                        }
                        Ok(Err(why)) => {
                            return Err(format!("daemon refused request: {why:?}").into());
                        }
                        Err(_) if Instant::now() >= end => break,
                        Err(e) => return Err(e.into()),
                    }
                }
            } else if owner.lifecycle == Lifecycle::Ready
                && !all
                && let Ok((stats, None)) = inventory(&s, &owner, &repo.id, end)
                && !stats["roots"].as_array().is_none_or(Vec::is_empty)
            {
                return Ok(true);
            }
        } else if !held(repo)? {
            return Ok(stopped);
        }
        if Instant::now() >= end {
            break;
        }
        thread::sleep(POLL);
    }
    if !held(repo)? {
        return Ok(true);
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
        fn held(&mut self) -> Result<bool> {
            Ok(self.held)
        }
    }

    #[test]
    fn schedule_a_retiring_stats_returns_false_without_unregister() {
        let mut ops = Scripted::new(true);
        ops.pings.push_back(Ok(pong(Lifecycle::Ready)));
        ops.stats.push_back(Ok(Ok(retiring_stats())));
        let retired =
            retire_nonblocking_with(&mut ops, WT, Instant::now() + Duration::from_secs(5)).unwrap();
        assert!(!retired);
        assert_eq!(ops.unregister_calls, 0);
    }

    #[test]
    fn schedule_b_busy_then_retiring_returns_false_without_retry() {
        let mut ops = Scripted::new(true);
        ops.pings.push_back(Ok(pong(Lifecycle::Ready)));
        ops.stats.push_back(Ok(Ok(active_stats())));
        ops.unregisters.push_back(Ok(Err(Refusal::Busy)));
        ops.stats.push_back(Ok(Ok(retiring_stats())));
        let retired =
            retire_nonblocking_with(&mut ops, WT, Instant::now() + Duration::from_secs(5)).unwrap();
        assert!(!retired);
        assert_eq!(ops.unregister_calls, 1);
    }

    #[test]
    fn busy_then_still_active_errors_without_replaying_unregister() {
        let mut ops = Scripted::new(true);
        ops.pings.push_back(Ok(pong(Lifecycle::Ready)));
        ops.stats.push_back(Ok(Ok(active_stats())));
        ops.unregisters.push_back(Ok(Err(Refusal::Busy)));
        ops.stats.push_back(Ok(Ok(active_stats())));
        let err = retire_nonblocking_with(&mut ops, WT, Instant::now() + Duration::from_secs(5))
            .unwrap_err();
        assert!(err.to_string().contains("Busy"), "{err}");
        assert_eq!(ops.unregister_calls, 1);
    }

    #[test]
    fn not_registered_then_absent_returns_true() {
        let mut ops = Scripted::new(true);
        ops.pings.push_back(Ok(pong(Lifecycle::Ready)));
        ops.stats.push_back(Ok(Ok(active_stats())));
        ops.unregisters.push_back(Ok(Err(Refusal::NotRegistered)));
        ops.stats.push_back(Ok(Ok(absent_stats())));
        let retired =
            retire_nonblocking_with(&mut ops, WT, Instant::now() + Duration::from_secs(5)).unwrap();
        assert!(retired);
        assert_eq!(ops.unregister_calls, 1);
    }

    #[test]
    fn unregister_ok_confirms_absent_or_yields_on_stopping() {
        let mut sibling = Scripted::new(true);
        sibling.pings.push_back(Ok(pong(Lifecycle::Ready)));
        sibling.stats.push_back(Ok(Ok(active_stats())));
        sibling.unregisters.push_back(Ok(Ok(object! {})));
        sibling.pings.push_back(Ok(pong(Lifecycle::Ready)));
        sibling.stats.push_back(Ok(Ok(absent_stats())));
        assert!(
            retire_nonblocking_with(&mut sibling, WT, Instant::now() + Duration::from_secs(5))
                .unwrap()
        );

        let mut last = Scripted::new(true);
        last.pings.push_back(Ok(pong(Lifecycle::Ready)));
        last.stats.push_back(Ok(Ok(active_stats())));
        last.unregisters.push_back(Ok(Ok(object! {})));
        last.pings.push_back(Ok(pong(Lifecycle::Stopping)));
        assert!(
            !retire_nonblocking_with(&mut last, WT, Instant::now() + Duration::from_secs(5))
                .unwrap()
        );
    }

    #[test]
    fn deadline_expiry_returns_typed_timeout_never_lock_diagnostic() {
        let mut ops = Scripted::new(true);
        ops.pings.push_back(Ok(pong(Lifecycle::Ready)));
        ops.stats.push_back(Ok(Ok(active_stats())));
        ops.unregisters
            .push_back(Err(io::Error::from(io::ErrorKind::TimedOut)));
        let err = retire_nonblocking_with(&mut ops, WT, Instant::now() + Duration::from_secs(5))
            .unwrap_err();
        let io_err = err
            .downcast_ref::<io::Error>()
            .expect("expected typed io::Error");
        assert_eq!(io_err.kind(), io::ErrorKind::TimedOut);
        assert!(!err.to_string().contains("still holds its lock"), "{err}");
    }

    #[test]
    fn disconnect_before_deadline_yields_while_held_and_retires_when_released() {
        let mut held = Scripted::new(true);
        held.pings.push_back(Ok(pong(Lifecycle::Ready)));
        held.stats.push_back(Ok(Ok(active_stats())));
        held.unregisters
            .push_back(Err(io::Error::from(io::ErrorKind::UnexpectedEof)));
        assert!(
            !retire_nonblocking_with(&mut held, WT, Instant::now() + Duration::from_secs(5))
                .unwrap()
        );

        let mut free = Scripted::new(false);
        free.pings.push_back(Ok(pong(Lifecycle::Ready)));
        free.stats.push_back(Ok(Ok(active_stats())));
        free.unregisters
            .push_back(Err(io::Error::from(io::ErrorKind::UnexpectedEof)));
        assert!(
            retire_nonblocking_with(&mut free, WT, Instant::now() + Duration::from_secs(5))
                .unwrap()
        );
    }
}
