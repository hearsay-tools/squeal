//! Drain TS worktrees before their shared store. Pin each endpoint through
//! the stop request and verify process exit separately from socket closure.
mod groups;
mod pin;
use super::{
    Result,
    active::{Active, Host, Kind, absent},
};
use pin::Pin;
use rusqlite::{Connection, OpenFlags};
use squeal_daemon::socket::{self, Request};
use squeal_json::object;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt},
    path::Path,
    thread,
    time::{Duration, Instant},
};

/// Only the initial comparison can restart a switch. Never after a stop.
#[derive(Debug)]
pub(super) struct InventoryChanged;
impl std::fmt::Display for InventoryChanged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("daemon inventory changed; check again")
    }
}
impl std::error::Error for InventoryChanged {}

impl Host {
    pub(super) fn alive(&self, p: &Active) -> Result<bool> {
        let pid = p.pid as f64;
        Ok(self
            .ps
            .process_table(Some(&[pid]), None)?
            .get(pid)
            .is_some_and(|r| r.start_ticks == p.ticks && r.state.as_ref().is_none_or(|s| s != "Z")))
    }
    pub fn stop(
        &self,
        listed: &[Active],
        io: &mut super::Io<'_>,
        retry_until: Option<Instant>,
    ) -> Result<Guards> {
        // Claim every native launch before stopping anyone. Otherwise the next
        // hook can replace a departing daemon before we even see its exit.
        let mut guards = Guards::default();
        let mut launches = BTreeSet::new();
        let by = Instant::now() + Duration::from_secs(20);
        let by = retry_until.map_or(by, |end| end.min(by));
        let mut told = false;
        for p in kept(listed).filter(|p| p.kind == Kind::Native) {
            if launches.insert(&p.common) {
                let path = p.scratch().and_then(|s| Ok(s.launch_lock()?));
                let path = path.map_err(|e| p.because(e));
                match path.and_then(|path| claim(&path, by, &mut told, io.stdout)) {
                    // Deleted since the list was made (032-1224).
                    Err(_) if vanished(p) => return Err(InventoryChanged.into()),
                    claimed => guards.native.push(claimed?),
                }
            }
        }
        // Before the census, so that what it names is what these hold.
        let mut pins = BTreeMap::new();
        for p in kept(listed) {
            if !pins.contains_key(&p.common) {
                pins.insert(&p.common, Pin::new(&p.common)?);
            }
        }
        if super::release::stable() {
            self.finish_groups(listed)?;
        }
        // The inventory may have changed while waiting for the launchers.
        let fresh = self.discover()?;
        if !kept(&fresh).eq(kept(listed)) || retry_until.is_some_and(|end| Instant::now() >= end) {
            // One that is ending has let go of its lock already, as the
            // daemon of a deleted worktree does: wait for it (032-1236).
            let ends = Instant::now() + Duration::from_secs(5);
            for old in kept(listed) {
                while !fresh.iter().any(|p| p.pid == old.pid) && self.alive(old)? {
                    if Instant::now() >= ends {
                        // A scan that missed a live daemon cannot authorize a switch.
                        return Err(InventoryChanged.to_string().into());
                    }
                    thread::sleep(Duration::from_millis(40));
                }
            }
            return Err(InventoryChanged.into());
        }
        // Only a clone that this census proved deleted is left out. One that
        // goes, moves or is replaced from here on refuses the switch.
        let there = |p: &Active| match pins.get(&p.common) {
            Some(Some(pin)) if !p.deleted => pin.check(),
            _ => Ok(()),
        };
        for p in kept(&fresh) {
            if let Some(Some(pin)) = pins.get(&p.common)
                && let Some(dir) = self.store_dir(p)
                && !pin.is(&dir)?
            {
                return Err(p.because(format!(
                    "its repository is now at {}. Nothing changed. Retry in a few seconds.",
                    dir.parent().unwrap_or(&dir).display()
                )));
            }
        }
        let end = Instant::now() + Duration::from_secs(60);
        // A daemon ends by itself once its clone or worktree is gone.
        let leaves = Instant::now() + Duration::from_secs(15);
        for p in &fresh {
            there(p)?;
            if !self.alive(p)? {
                continue;
            }
            let sent = match p.kind {
                Kind::Native if p.deleted => ask_deleted(p),
                Kind::Native => native(p, end),
                _ => legacy(p),
            };
            let mut until = if p.deleted { leaves } else { end };
            // A TS store can retire itself when the last worktree leaves.
            if let Err(e) = sent
                && !p.deleted
                && (p.kind != Kind::Store || p.endpoint.exists())
            {
                there(p)?;
                // Only a linked worktree can go while its store stays.
                if p.kind != Kind::Ts || !absent(&p.root) {
                    return Err(p.because(e));
                }
                until = leaves;
            }
            while self.alive(p)? {
                if Instant::now() < until {
                    thread::sleep(Duration::from_millis(40));
                } else if p.deleted {
                    // It has no store to harm. A new clone has its own lock.
                    writeln!(
                        io.stdout,
                        "PID {} did not end. Its clone was deleted: it was left out.",
                        p.pid
                    )?;
                    break;
                } else {
                    there(p)?;
                    return Err(p.because("did not stop"));
                }
            }
        }
        for (common, pin) in &pins {
            let dir = common.join("squeal");
            match pin {
                Some(pin) => pin.check()?,
                None if absent(&dir) => continue,
                None => return Err("a daemon started during cutover; retry".into()),
            }
            guards
                .flush(&dir, launches.contains(*common))
                .map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        if kept(&self.discover()?).next().is_some() {
            return Err("a daemon started during cutover; retry".into());
        }
        // What was flushed by path is what the census found.
        for pin in pins.values().flatten() {
            pin.check()?;
        }
        Ok(guards)
    }
}

/// Those whose store exists.
fn kept(list: &[Active]) -> impl Iterator<Item = &Active> {
    list.iter().filter(|p| !p.deleted)
}
fn vanished(p: &Active) -> bool {
    absent(&p.common.join("squeal"))
}

fn ask_deleted(p: &Active) -> Result<()> {
    let by = Instant::now() + Duration::from_secs(2);
    let pid = u32::try_from(p.pid)?;
    Ok(socket::shutdown_deleted(&p.endpoint, &p.common, pid, by)?)
}
fn native(p: &Active, end: Instant) -> Result<()> {
    let s = p.scratch()?;
    let owner = socket::ping_any(&s, end)?;
    if Some(&owner.incarnation) != p.incarnation.as_ref() {
        return Err("native daemon changed".into());
    }
    let reply = socket::call(&s, &owner, &Request::Shutdown, end)?
        .map_err(|why| format!("shutdown refused: {why:?}"))?;
    if reply["failed"].as_bool() == Some(true) || reply["cleanupFailed"].as_bool() == Some(true) {
        return Err("daemon cleanup failed".into());
    }
    Ok(())
}
fn legacy(p: &Active) -> Result<()> {
    let pin = || {
        let m = p.endpoint.symlink_metadata()?;
        if !m.file_type().is_socket() || m.uid() != squeal_presence::host::uid() {
            return Err(io::Error::other("unsafe TS endpoint"));
        }
        Ok((m.dev(), m.ino(), m.ctime(), m.ctime_nsec()))
    };
    let initial = pin()?;
    let ask = |kind: &str| -> Result<squeal_json::Value> {
        let by = Instant::now() + crate::remote::TIMEOUT;
        let v =
            crate::remote::ask_checked(&p.endpoint, &object! {"type"=>kind}, 65536, by, || {
                if pin()? != initial {
                    return Err(io::Error::other("TS socket changed"));
                }
                Ok(())
            })?
            .ok_or("TS socket unavailable")?;
        if v["ok"].as_bool() != Some(true) || v["type"] != kind {
            return Err(format!("TS {kind} refused").into());
        }
        Ok(v)
    };
    let ping = ask("ping")?;
    if ping["pid"] != p.pid || ping["root"].as_str() != p.root.to_str() {
        return Err("TS daemon identity changed".into());
    }
    ask("stop")?;
    Ok(())
}

fn open_lock(path: &Path) -> io::Result<fs::File> {
    fs::OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
}

fn claim(path: &Path, by: Instant, told: &mut bool, out: &mut dyn io::Write) -> Result<fs::File> {
    let file = open_lock(path).map_err(|e| format!("{}: {e}", path.display()))?;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(fs::TryLockError::Error(e)) => return Err(e.into()),
            Err(fs::TryLockError::WouldBlock) => (),
        }
        if !*told {
            writeln!(
                out,
                "Waiting up to 20 s for Squeal to finish launching daemons"
            )?;
            out.flush()?;
            *told = true;
        }
        if Instant::now() >= by {
            return Err(format!(
                "{} is busy. Close the sessions using this repository and retry. Nothing changed.",
                path.display()
            )
            .into());
        }
        thread::sleep(Duration::from_millis(10));
    }
}

#[derive(Default)]
pub(super) struct Guards {
    native: Vec<fs::File>,
    legacy: Vec<Connection>,
}
impl Guards {
    fn flush(&mut self, dir: &Path, claimed: bool) -> Result<()> {
        if dir.canonicalize()? != dir
            || dir.symlink_metadata()?.uid() != squeal_presence::host::uid()
        {
            return Err("unsafe store directory".into());
        }
        for name in ["daemon-launch.lock", "daemon-lifetime.lock"] {
            let path = dir.join(name);
            if claimed && name == "daemon-launch.lock" {
                continue;
            }
            if path.try_exists()? {
                let file = open_lock(&path)?;
                file.try_lock()?;
                self.native.push(file);
            }
        }
        let locks = dir.join("locks");
        if locks.try_exists()? {
            if !locks.symlink_metadata()?.is_dir() {
                return Err("unsafe store locks".into());
            }
            for entry in fs::read_dir(locks)? {
                let entry = entry?;
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if name.ends_with(".sqlite") && !name.starts_with("waiter-") {
                    use crate::lifecycle::store::{busy, lock};
                    match lock(&entry.path(), false, Duration::ZERO) {
                        Ok(held) => self.legacy.push(held),
                        Err(e) if busy(e.as_ref()) => {
                            return Err("a daemon started during cutover; retry".into());
                        }
                        Err(e) => return Err(e),
                    }
                }
            }
        }
        for name in ["store.sqlite", "code.sqlite", "lint.sqlite"] {
            checkpoint(dir, name)?;
        }
        Ok(())
    }
}
fn safe_database(dir: &Path, name: &str) -> Result<std::path::PathBuf> {
    // SQLite NOFOLLOW also rejects system aliases such as macOS /var.
    // Resolve only the directory, never a database or one of its sidecars.
    let dir = dir.canonicalize()?;
    let path = dir.join(name);
    for suffix in ["", "-wal", "-shm", "-journal"] {
        match dir.join(format!("{name}{suffix}")).symlink_metadata() {
            Ok(m) if m.is_file() && m.nlink() == 1 => (),
            Ok(_) => return Err(format!("unsafe store {}", path.display()).into()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(path)
}
fn checkpoint(dir: &Path, name: &str) -> Result<()> {
    let path = safe_database(dir, name)?;
    if path.try_exists()? && path.metadata()?.len() != 0 {
        let db = Connection::open_with_flags(
            &path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        db.busy_timeout(Duration::from_secs(2))?;
        let (busy, frames, copied): (i64, i64, i64) =
            db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?;
        if busy != 0 || frames > 0 || copied > 0 {
            return Err(format!("WAL checkpoint failed: {}", path.display()).into());
        }
    }
    let wal = dir.join(format!("{name}-wal"));
    if wal.try_exists()? && wal.metadata()?.len() != 0 {
        return Err(format!("WAL not empty: {}", wal.display()).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checkpoint_resolves_parent_but_not_store_links() {
        use std::os::unix::fs::symlink;
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().canonicalize().unwrap();
        let alias = dir.join("alias");
        symlink(&dir, &alias).unwrap();
        let db = Connection::open(dir.join("store.sqlite")).unwrap();
        db.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE t(n);")
            .unwrap();
        checkpoint(&alias, "store.sqlite").unwrap();
        symlink("store.sqlite", dir.join("linked.sqlite")).unwrap();
        assert!(checkpoint(&alias, "linked.sqlite").is_err());
    }
    #[test]
    fn refuses_busy_wal_then_truncates_without_losing_committed_rows() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().canonicalize().unwrap();
        let path = dir.join("store.sqlite");
        let db = Connection::open(path).unwrap();
        db.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE t(n); INSERT INTO t VALUES(42); BEGIN IMMEDIATE; INSERT INTO t VALUES(0);").unwrap();
        assert!(checkpoint(&dir, "store.sqlite").is_err());
        db.execute_batch("ROLLBACK").unwrap();
        checkpoint(&dir, "store.sqlite").unwrap();
        assert_eq!(dir.join("store.sqlite-wal").metadata().unwrap().len(), 0);
        assert_eq!(
            db.query_row("SELECT n FROM t", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            42
        );
    }

    mod other_version;
}
