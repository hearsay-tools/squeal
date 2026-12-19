//! Delete only this clone's fixed store and, on request, the named root's
//! config. A recorded root is for locating a daemon, never a deletion target.
use super::{Duration, Instant, Io, POLL, Repo, Result, git, legacy, native, now, stat, store};
use squeal_store::layout;
use std::{
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    thread,
};

pub(super) fn run(repo: &Repo, config: bool, io: &mut Io<'_>) -> Result<u8> {
    let path = repo.root.join("squeal.config.json");
    let mut removed = vec![];
    let mut failures = vec![];
    let config_file = stat(&path)?;
    if config && config_file.is_some_and(|m| !m.is_file() || m.nlink() != 1) {
        return Err(format!("unsafe config path {}", path.display()).into());
    }
    if let Some(dir) = stat(&repo.dir)? {
        check(&repo.dir, dir.dev())?;
        let end = Instant::now() + Duration::from_secs(5);
        let _launch = native::try_guard(repo, "daemon-launch.lock")?;
        let mut stopped = stop_trees(repo, now(io))?;
        if native::stop(repo, true, end)? && !stopped.contains(&repo.root) {
            stopped.push(repo.root.clone());
        }
        let _life = native::try_guard(repo, native::LIFETIME)?;
        let _locks = hold_locks(repo, end)?;
        let current = repo.dir.symlink_metadata()?;
        if (dir.dev(), dir.ino()) != (current.dev(), current.ino()) || !current.is_dir() {
            return Err("store changed during remove".into());
        }
        check(&repo.dir, dir.dev())?;
        if !stopped.is_empty() {
            writeln!(io.stdout, "Stopped the daemons of:")?;
            for root in stopped {
                writeln!(io.stdout, "  {}", root.display())?;
            }
        }
        match fs::remove_dir_all(&repo.dir) {
            Ok(()) => removed.push(format!(
                "{} (store, locks, run logs, repository id)",
                repo.dir.display()
            )),
            Err(e) => failures.push(format!(
                "{}: could not delete it ({e}); delete it by hand",
                repo.dir.display()
            )),
        }
    }
    if config && stat(&path)?.is_some() {
        let tracked = git(repo)
            .args(["ls-files", "-z", "--", "squeal.config.json"])
            .output()?
            .stdout;
        let suffix = if tracked.is_empty() {
            ""
        } else {
            " (tracked by git: the deletion is a change to commit)"
        };
        match fs::remove_file(&path) {
            Ok(()) => removed.push(format!("{}{suffix}", path.display())),
            Err(e) => failures.push(format!(
                "{}: could not delete it ({e}); delete it by hand",
                path.display()
            )),
        }
    }
    if removed.is_empty() && failures.is_empty() {
        writeln!(
            io.stdout,
            "Nothing to remove: no Squeal store for this repository."
        )?;
    }
    if !removed.is_empty() {
        writeln!(io.stdout, "Removed:")?;
        for line in removed {
            writeln!(io.stdout, "  {line}")?;
        }
    }
    writeln!(io.stdout, "Still there:")?;
    for line in &failures {
        writeln!(io.stdout, "  {line}")?;
    }
    if stat(&path)?.is_some() {
        writeln!(
            io.stdout,
            "  {}: the next Claude Code session here starts Squeal again. It is committed; delete it, or run squeal remove --config.",
            path.display()
        )?;
    }
    let trees = git(repo)
        .args(["worktree", "list", "--porcelain", "-z"])
        .output()?;
    for other in String::from_utf8_lossy(&trees.stdout)
        .split('\0')
        .filter_map(|s| s.strip_prefix("worktree "))
    {
        let other = Path::new(other).join("squeal.config.json");
        if other != path && other.symlink_metadata().is_ok_and(|m| m.is_file()) {
            writeln!(
                io.stdout,
                "  {}: the next Claude Code session there starts Squeal again. Delete it there, or run squeal remove --config in that worktree.",
                other.display()
            )?;
        }
    }
    writeln!(
        io.stdout,
        "  The plugin: claude plugin uninstall squeal@hearsay --scope project (the scope it was installed with)."
    )?;
    Ok(if failures.is_empty() { 0 } else { 3 })
}
fn check(path: &Path, dev: u64) -> Result<()> {
    for entry in fs::read_dir(path)? {
        let p = entry?.path();
        // Temporary WAL files may disappear as a writer exits.
        let Some(m) = stat(&p)? else { continue };
        if m.is_symlink() || m.dev() != dev || m.is_file() && m.nlink() != 1 {
            return Err(format!("unsafe store path {}", p.display()).into());
        }
        if m.is_dir() {
            check(&p, dev)?;
        }
    }
    Ok(())
}
fn stop_trees(repo: &Repo, at: i64) -> Result<Vec<PathBuf>> {
    let mut roots = vec![repo.root.clone()];
    if let Some(db) = repo.db()? {
        let mut stmt = db.prepare("SELECT id,root FROM worktrees WHERE common_dir=?")?;
        let rows = stmt.query_map([repo.common().to_string_lossy()], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (id, root) = row?;
            let path = PathBuf::from(&root);
            if path != repo.root
                && path.is_absolute()
                && id == layout::worktree_id_of_real_path(&root)
                && (!path.try_exists()?
                    || layout::resolve_common_dir(&path)?.as_deref() == Some(repo.common()))
            {
                roots.push(path);
            }
        }
    }
    let mut stopped = vec![];
    for root in roots {
        let tree = Repo {
            id: layout::worktree_id_of_real_path(&root.to_string_lossy()),
            root,
            dir: repo.dir.clone(),
        };
        if let Some(p) = legacy::ping(&tree, tree.read()?.record.as_ref(), at)? {
            p.ask("stop")?;
            stopped.push(tree.root);
        }
    }
    Ok(stopped)
}
fn hold_locks(repo: &Repo, end: Instant) -> Result<Vec<rusqlite::Connection>> {
    let dir = repo.dir.join("locks");
    if stat(&dir)?.is_none() {
        return Ok(vec![]);
    }
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let name = path.file_name().unwrap().to_string_lossy();
        if name.ends_with(".sqlite") && !name.starts_with("waiter-") {
            paths.push((name.starts_with("store-"), path));
        }
    }
    // Store processes outlive worktree daemons. Take their locks last.
    paths.sort();
    let mut held = Vec::new();
    for (process, path) in paths {
        loop {
            if process {
                legacy::store_stop(repo);
            }
            match store::lock(&path, false, Duration::ZERO) {
                Ok(db) => {
                    held.push(db);
                    break;
                }
                Err(e) if store::busy(e.as_ref()) => (),
                Err(e) => return Err(e),
            }
            if Instant::now() >= end {
                let what = if process { "store process" } else { "daemon" };
                return Err(format!("the {what} for {} did not stop; nothing was removed. It may be finishing a test run: try again, or stop it with squeal stop.",path.display()).into());
            }
            thread::sleep(POLL);
        }
    }
    Ok(held)
}
