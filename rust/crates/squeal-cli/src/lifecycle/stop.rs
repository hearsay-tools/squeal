use super::{
    Duration, Instant, Io, POLL, Repo, Result, SOCKET, command, guard, legacy, marks, native, now,
    store,
};
use squeal_daemon::{
    launch::{self, Registration, Target},
    scratch::Scratch,
    socket::{self, Lifecycle, Refusal, Request},
};
use std::{ops::ControlFlow, path::Path, sync::mpsc, thread};
mod checkout;
pub(crate) use checkout::{DeadRetire, checkout_reads, retire_dead};
pub(super) mod process;
pub(super) use checkout::at;
use squeal_store::layout;

pub(super) fn run(repo: &Repo, until: bool, io: &mut Io<'_>) -> Result<u8> {
    let hold = if until { guard::holding(repo)? } else { None };
    let permit = hold.as_ref().and_then(|_| guard::arm(repo).ok());
    let tree = marks::print(repo);
    // Install the mark once the socket closes, before waiting for a legacy
    // lock or children. A hook during that wait must not restart this root.
    let mut mark = None;
    let stopped = retire(repo, io, until, |at, end| {
        mark = Some(marks::leave(repo, tree, until, at, end, permit));
    })?;
    let root = repo.root.display();
    let line = if stopped {
        format!("Squeal daemon stopped for {root}")
    } else {
        format!("No daemon running for {root}")
    };
    let held = match mark.ok_or("stop not confirmed")? {
        Ok(ControlFlow::Continue(held)) => held,
        Ok(ControlFlow::Break(why)) => return Err(why.into()),
        Err(e) if until => {
            writeln!(
                io.stderr,
                "squeal: could not record the stop: {e}; a hook may start a daemon again"
            )?;
            writeln!(io.stdout, "{line}")?;
            return Ok(1);
        }
        Err(e) => {
            writeln!(
                io.stderr,
                "squeal: could not record the stop, so a hook may start a daemon again: {e}"
            )?;
            false
        }
    };
    let cmd = command(io);
    let clause = if held {
        format!("it stays stopped until `{cmd} start`: no edit or Git operation starts one")
    } else {
        format!("`{cmd} stop --until-start` keeps it stopped through edits and Git operations")
    };
    writeln!(io.stdout, "{line}; {clause}")?;
    Ok(0)
}
fn retire(
    repo: &Repo,
    io: &mut Io<'_>,
    until: bool,
    closed: impl FnOnce(i64, Option<Instant>),
) -> Result<bool> {
    let at = now(io);
    let state = repo.read()?;
    let ping = legacy::ping(repo, state.record.as_ref(), at)?;
    if let Some(p) = ping {
        stop_legacy(repo, &p, state.record.as_ref(), false, || {
            closed(now(io), None)
        })?;
        return Ok(true);
    }
    // 032-436: a native owner holds this root's legacy lock while it is
    // registered. Waiting for it first would wait on the stop not yet sent.
    let end = Instant::now() + Duration::from_secs(60);
    let (native_held, stopped) = thread::scope(|scope| -> Result<_> {
        // Unregister can be silent for the whole first scan. No second RPC.
        let (done, wait) = mpsc::channel::<()>();
        let call = scope.spawn(move || {
            let _done = done;
            free_or_native(repo)
                .and_then(|held| native::stop(repo, false, end).map(|s| (held, s)))
                .map_err(|e| e.to_string())
        });
        if let Err(mpsc::RecvTimeoutError::Timeout) = wait.recv_timeout(Duration::from_secs(1)) {
            let _ = writeln!(
                io.stderr,
                "squeal: waiting for the daemon to finish the worktree's first scan or save its results and release its lock: {}",
                repo.root.display()
            );
        }
        Ok(call.join().unwrap()?)
    })?;
    // A held stop checks this root's lock before publishing the mark, so
    // there is no fallible wait after it. Plain stops retain stable's order.
    closed(now(io), Some(end));
    if native_held && !until {
        // The owner released it before its retirement returned. A holder now
        // is a legacy daemon that started meanwhile, or one still exiting.
        let state = repo.read()?;
        if let Some(p) = legacy::ping(repo, state.record.as_ref(), at)? {
            stop_legacy(repo, &p, state.record.as_ref(), false, || {})?;
            return Ok(true);
        }
        wait_lock(repo, None)?;
    }
    Ok(stopped)
}
/// How often a lock wait asks the clone daemon whether it is the holder.
pub(super) const NATIVE_EVERY: Duration = Duration::from_millis(250);
/// `wait_lock`, except that it ends with `true` as soon as this root's own
/// native owner is seen holding the lock: taken just after the first free
/// check, or missed by one Stats read, it is asked again within the wait.
fn free_or_native(repo: &Repo) -> Result<bool> {
    let end = Instant::now() + Duration::from_secs(30);
    let mut ask = Instant::now();
    while !store::free(repo)? {
        if Instant::now() >= ask {
            if native_holds(repo, &mut false)? {
                return Ok(true);
            }
            ask = Instant::now() + NATIVE_EVERY;
        }
        if Instant::now() >= end {
            return Err(still_locked(repo, None).into());
        }
        thread::sleep(POLL);
    }
    Ok(false)
}
/// 032-436: whether the holder of this root's legacy lock is its own native
/// owner. Positive evidence only: the clone daemon answers ready and its
/// inventory under that same incarnation has this worktree's own settled
/// row, active or retiring (a startup intent or `starting` row may still
/// wait behind a legacy holder; a sibling's row never counts). Where
/// `/proc/locks` is readable, the lock's holders must be that daemon's pid
/// and nothing else, and at least one (`holders_are`). Where it is not
/// (Darwin), the settled row decides: a wrong answer then only stops the
/// native registration, which refuses behind a foreign holder anyway, and
/// the usual lock wait follows; start still needs a served Status. `busy`:
/// whether that daemon runs but was too busy to say (032-681).
pub(super) fn native_holds(repo: &Repo, busy: &mut bool) -> Result<bool> {
    if !native::held(repo)? {
        return Ok(false);
    }
    let Ok(s) = Scratch::open_live(&repo.root) else {
        return Ok(false);
    };
    let end = Instant::now() + SOCKET;
    let Ok(owner) = socket::ping_any(&s, end) else {
        return Ok(false);
    };
    if owner.lifecycle != Lifecycle::Ready {
        return Ok(false);
    }
    let stats = socket::call(&s, &owner, &Request::Stats, end);
    *busy = matches!(stats, Ok(Err(Refusal::Busy)));
    let Ok(Ok(stats)) = stats else {
        return Ok(false);
    };
    let settled = matches!(
        launch::target_state(&stats, &owner.incarnation, &repo.id),
        Ok(Target::Settled(
            Registration::Active(_) | Registration::Retiring(_)
        ))
    );
    let Some(pid) = stats["pid"].as_i64().filter(|_| settled) else {
        return Ok(false);
    };
    Ok(holders_are(
        process::holder_pids(&repo.lock()).as_deref(),
        pid,
    ))
}
/// The holder half of `native_holds`. `Some` (`/proc/locks` read): at least
/// one holder and every one `pid`; an empty list proves nothing, and a pid
/// the reader's namespace cannot see shows as none. `None` (Darwin, or no
/// readable `/proc/locks`): no pid evidence exists, so the caller's own
/// settled row in a Ready inventory decides. Nothing is ever signalled on
/// this answer: it only orders the native stop before the lock wait.
fn holders_are(pids: Option<&[f64]>, pid: i64) -> bool {
    pids.is_none_or(|pids| !pids.is_empty() && pids.iter().all(|&p| p == pid as f64))
}
fn still_locked(repo: &Repo, marks: Option<&process::Marks>) -> String {
    let holders = process::holders(&repo.lock());
    let left = marks.map(|m| m.left()).unwrap_or_default();
    let extra = if left.is_empty() {
        String::new()
    } else {
        format!("; {}", left.join("; "))
    };
    format!(
        "Stop requested; the daemon for {} closed its socket but still holds its lock after 30 s{holders}{extra}",
        repo.root.display()
    )
}
/// 032-542: this stop ended its target, and a later daemon serves the root.
pub(super) fn overtaken(repo: &Repo, until: bool, served: bool) -> String {
    let advice = if served {
        "an explicit `squeal start` won"
    } else if until {
        "end the session there and repeat the stop"
    } else {
        "a session can restart it; use `squeal stop --until-start`"
    };
    format!(
        "The worktree at {} stopped and started again while this stop ran; {advice}",
        repo.root.display()
    )
}
/// Its target is gone: an active registration here is a successor's, which
/// holds the lock for as long as it serves.
fn wait_lock(repo: &Repo, marks: Option<&process::Marks>) -> Result<()> {
    let end = Instant::now() + Duration::from_secs(30);
    let mut ask = Instant::now();
    while !store::free(repo)? {
        if Instant::now() >= ask {
            if native::registered(repo).is_ok_and(|id| id.is_some()) {
                return Err(overtaken(repo, false, false).into());
            }
            ask = Instant::now() + NATIVE_EVERY;
        }
        if Instant::now() >= end {
            return Err(still_locked(repo, marks).into());
        }
        thread::sleep(POLL);
    }
    Ok(())
}
fn stop_legacy(
    repo: &Repo,
    p: &legacy::Ping,
    record: Option<&store::Record>,
    gone: bool,
    closed: impl FnOnce(),
) -> Result<bool> {
    let marks = process::Marks::capture(p, record);
    p.ask("stop")?;
    let end = Instant::now() + Duration::from_secs(60);
    let root = repo.root.display();
    while p.current() {
        if let Err(e) = p.ask("ping")
            && e.downcast_ref::<std::io::Error>()
                .is_some_and(super::absent)
        {
            break;
        }
        if Instant::now() >= end {
            return Err(format!(
                "Stop requested; the daemon for {root} (pid {}) still serves after 60 s",
                p.pid
            )
            .into());
        }
        thread::sleep(POLL);
    }
    closed();
    if gone {
        let end = Instant::now() + Duration::from_secs(30);
        while marks.runs() {
            if Instant::now() >= end {
                return Err(format!("Stop requested; the daemon for {root} (pid {}) closed its socket but still runs after 30 s",p.pid).into());
            }
            thread::sleep(POLL);
        }
    } else {
        wait_lock(repo, Some(&marks))?;
    }
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        let left = marks.left();
        if left.is_empty() {
            return Ok(marks.traced());
        }
        if Instant::now() >= end {
            let what = if left.len() == 1 {
                "a process it started still runs".into()
            } else {
                format!("{} processes it started still run", left.len())
            };
            return Err(format!(
                "Stop requested; the daemon for {root} stopped, but {what} after 10 s: {}",
                left.join("; ")
            )
            .into());
        }
        thread::sleep(POLL);
    }
}
// A deleted path must not silently resolve to the surrounding checkout.
pub(super) fn removed(path: &Path, io: &mut Io<'_>) -> Result<u8> {
    let mut parent = path;
    while super::stat(parent)?.is_none() {
        parent = parent.parent().ok_or("missing ancestor")?;
    }
    let root = parent.canonicalize()?.join(path.strip_prefix(parent)?);
    let id = layout::worktree_id_of_real_path(&root.to_string_lossy());
    let mut repo = Repo {
        root,
        id,
        dir: Default::default(),
    };
    let mut known = false;
    for base in [parent, &io.cwd] {
        let Some(current) = layout::find_worktree_root(base) else {
            continue;
        };
        let home = Repo::resolve(current)?;
        let Some(db) = home.db()? else { continue };
        if db.query_row(
            "SELECT EXISTS(SELECT 1 FROM worktrees WHERE id=? AND root=?)",
            (&repo.id, repo.root.to_string_lossy()),
            |r| r.get::<_, bool>(0),
        )? {
            repo.dir = home.dir;
            known = true;
            break;
        }
    }
    let record = if known { repo.read()?.record } else { None };
    let root = repo.root.display();
    if let Some(p) = legacy::ping(&repo, record.as_ref(), now(io))? {
        let traced = stop_legacy(&repo, &p, record.as_ref(), true, || {})?;
        if !traced {
            writeln!(
                io.stdout,
                "Squeal daemon stopped for {root}, which does not exist; whether a process it started still runs is unknown"
            )?;
            return Ok(1);
        }
    } else if !known {
        return Err(format!("{} does not exist; nothing stopped", path.display()).into());
    } else if !native::stop(&repo, false, Instant::now() + Duration::from_secs(60))? {
        writeln!(
            io.stdout,
            "No daemon running for {root}, which does not exist; nothing stopped"
        )?;
        return Ok(0);
    }
    writeln!(
        io.stdout,
        "Squeal daemon stopped for {root}, which does not exist, and no process it started still runs"
    )?;
    Ok(0)
}
#[cfg(test)]
mod tests {
    #[test]
    fn holder_evidence_none_empty_and_mismatch() {
        use super::holders_are;
        assert!(holders_are(None, 7), "no pid inspection: the row decides");
        assert!(!holders_are(Some(&[]), 7), "readable but empty");
        assert!(holders_are(Some(&[7.0]), 7));
        assert!(
            holders_are(Some(&[7.0, 7.0]), 7),
            "one entry per byte range"
        );
        assert!(!holders_are(Some(&[8.0]), 7), "another holder");
        assert!(!holders_are(Some(&[7.0, 8.0]), 7), "shared with another");
    }
}
