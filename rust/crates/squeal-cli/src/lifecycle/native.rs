//! Clone protocol: every action is fenced by the greeting, and every
//! worktree action by its registration. Only remove asks the clone to exit.
use super::{Instant, POLL, Repo, Result, SOCKET, absent, stat};
use squeal_daemon::{
    launch::{self, LiveLaunch},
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
fn target_retiring(stats: &Value, server: &str, id: &str) -> io::Result<bool> {
    if stats["server"].as_str() != Some(server) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let rows = stats["roots"]
        .as_array()
        .ok_or(io::ErrorKind::InvalidData)?;
    for row in rows {
        let worktree = row["worktree"].as_str().ok_or(io::ErrorKind::InvalidData)?;
        let phase = row["phase"].as_str().ok_or(io::ErrorKind::InvalidData)?;
        if worktree == id && phase == "retiring" {
            return Ok(true);
        }
    }
    Ok(false)
}
pub(super) fn is_retiring(repo: &Repo, end: Instant) -> Result<bool> {
    if stat(&repo.dir.join(LIFETIME))?.is_none() {
        return Ok(false);
    }
    let anchor = if repo.root.try_exists()? {
        &repo.root
    } else {
        repo.common().parent().ok_or("missing clone root")?
    };
    let s = Scratch::open_live(anchor)?;
    let owner = match socket::ping(&s, end.min(Instant::now() + SOCKET)) {
        Ok(owner) => owner,
        Err(e) if absent(&e) => return Ok(false),
        Err(e) => return Err(e.into()),
    };
    if owner.lifecycle == Lifecycle::Stopping {
        return Ok(true);
    }
    if owner.lifecycle != Lifecycle::Ready {
        return Ok(false);
    }
    let stats = call(&s, &owner, Request::Stats, end)?;
    Ok(target_retiring(&stats, &owner.incarnation, &repo.id)?)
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
                if !all && target_retiring(&stats, &owner.incarnation, &repo.id)? {
                    stopped = true;
                    stopping = Some(owner.incarnation);
                } else {
                    let reg = launch::registration(&stats, &owner.incarnation, &repo.id)?;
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
                            if target_retiring(&now, &owner.incarnation, &repo.id)? {
                                stopped = true;
                                stopping = Some(owner.incarnation);
                            } else if launch::registration(&now, &owner.incarnation, &repo.id)?
                                .is_none()
                            {
                                return Ok(stopped);
                            } else {
                                return Err("daemon refused request: Busy".into());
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
