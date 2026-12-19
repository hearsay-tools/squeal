use super::{
    Duration, Instant, Io, POLL, Repo, Result, command, legacy, marks, native, now, store,
};
use std::{path::Path, thread};
mod checkout;
pub(crate) use checkout::{DeadRetire, checkout_reads, retire_dead};
pub(super) mod process;
pub(super) use checkout::at;
use squeal_store::layout;

pub(super) fn run(repo: &Repo, until: bool, io: &mut Io<'_>) -> Result<u8> {
    let tree = marks::print(repo);
    // Install the mark once the socket closes, before waiting for a legacy
    // lock or children. A hook during that wait must not restart this root.
    let mut mark = None;
    let stopped = retire(repo, now(io), || {
        mark = Some(marks::leave(repo, tree, until, now(io)));
    })?;
    let root = repo.root.display();
    let line = if stopped {
        format!("Squeal daemon stopped for {root}")
    } else {
        format!("No daemon running for {root}")
    };
    let held = match mark.ok_or("stop not confirmed")? {
        Ok(held) => held,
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
fn retire(repo: &Repo, at: i64, closed: impl FnOnce()) -> Result<bool> {
    let state = repo.read()?;
    let ping = legacy::ping(repo, state.record.as_ref(), at)?;
    if let Some(p) = ping {
        stop_legacy(repo, &p, state.record.as_ref(), false, closed)?;
        return Ok(true);
    }
    wait_lock(repo, None)?;
    let stopped = native::stop(repo, false, Instant::now() + Duration::from_secs(60))?;
    closed();
    Ok(stopped)
}
fn wait_lock(repo: &Repo, marks: Option<&process::Marks>) -> Result<()> {
    let end = Instant::now() + Duration::from_secs(30);
    while !store::free(repo)? {
        if Instant::now() >= end {
            let holders = process::holders(&repo.lock());
            let left = marks.map(|m| m.left()).unwrap_or_default();
            let extra = if left.is_empty() {
                String::new()
            } else {
                format!("; {}", left.join("; "))
            };
            return Err(format!("Stop requested; the daemon for {} closed its socket but still holds its lock after 30 s{holders}{extra}",repo.root.display()).into());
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
