//! Spec 030 D5: serialize check / take / publish with the TS gate. The open
//! SQLite connection, not the mark, owns the permit until the child exits.
mod marks;
use super::Session;
use crate::Io;
use marks::{Mark, Peers, Tree};
use rusqlite::{Connection, OpenFlags};
use squeal_policy::user::load_user_config;
use squeal_presence::host::pool::{Owner, take_permit};
use squeal_presence::host::{self, HostEnv};
use std::{
    fs, io,
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process, thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

/// `loadUserConfig({ env }).config.capacity.hostSlots` (`local-permit.ts`): D11's rules, cut to
/// the CPUs, and no project cap for a host-only command. A file Rust refuses to read is an
/// error: nothing may start on a guessed width (032 D16).
fn slots(env: &HostEnv) -> io::Result<i64> {
    let cpus = host::host_load().cpus.max(1) as usize;
    Ok(load_user_config(&host::user_config_path(env), cpus)?.host_slots as i64)
}

/// Why no permit was taken: the settings, read before any pool state, or the pool itself.
enum NotTaken {
    Settings(io::Error),
    Pool(String),
}

fn take(path: &Path, id: &str) -> rusqlite::Result<Option<Connection>> {
    let owner = Owner {
        pid: process::id(),
        worktree_id: id.to_owned(),
    };
    take_permit(path, &owner, &now)
}

pub(super) struct Permit {
    mark: Mark,
    _db: Connection,
    tree: Tree,
    pub index: i64,
    pub slots: i64,
    cores: f64,
    refreshed: Instant,
}
impl Permit {
    pub fn refresh(&mut self) {
        if self.refreshed.elapsed() < Duration::from_secs(10) {
            return;
        }
        self.refreshed = Instant::now();
        if let Some(cores) = self.tree.read() {
            self.cores = cores;
        }
        if let Err(e) = self.mark.publish(Some(self.index), self.cores) {
            eprintln!("squeal: exec permit mark not refreshed: {e}");
        }
    }
}

pub(super) fn acquire(s: &Session<'_>, io: &mut Io<'_>) -> Result<Permit, u8> {
    let env = HostEnv::from_env(io.env, &host::home_dir);
    // Before the pool directory, a mark, the gate or a lock: a refusal leaves none of them.
    let result = match slots(&env) {
        Ok(count) => wait(s, io, &env, count).map_err(NotTaken::Pool),
        Err(e) => Err(NotTaken::Settings(e)),
    };
    if let Some((code, _)) = s.signals.pending() {
        let _ = writeln!(
            io.stderr,
            "squeal {}: `{}` did not start: stopped while it waited for a host permit",
            s.name, s.text
        );
        return Err(code);
    }
    result.map_err(|e| {
        let _ = match e {
            // Another command's hold may be live: say only what happened to this one.
            NotTaken::Settings(e) => writeln!(
                io.stderr,
                "squeal {}: `{}` did not start: {e}",
                s.name, s.text
            ),
            NotTaken::Pool(e) => writeln!(
                io.stderr,
                "squeal {}: nothing is on hold and `{}` did not start: {e}",
                s.name, s.text
            ),
        };
        125
    })
}

fn pool_dir(env: &HostEnv) -> io::Result<PathBuf> {
    // SQLite NOFOLLOW checks the entire path. Resolve runtime aliases (e.g.
    // macOS /var), never the pool name or any of its entries.
    let pool = host::slow_slot_dir(env, host::uid());
    let prefix = pool.parent().expect("absolute pool path");
    fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(prefix)?;
    let dir = prefix.canonicalize()?.join(pool.file_name().unwrap());
    if let Err(e) = fs::DirBuilder::new().mode(0o700).create(&dir)
        && e.kind() != io::ErrorKind::AlreadyExists
    {
        return Err(e);
    }
    let meta = fs::File::options()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(&dir)?
        .metadata()?;
    if meta.uid() != host::uid() || meta.mode() & 0o077 != 0 {
        return Err(io::Error::other("capacity pool directory is not private"));
    }
    Ok(dir)
}

fn wait(s: &Session<'_>, io: &mut Io<'_>, env: &HostEnv, count: i64) -> Result<Permit, String> {
    let error = |e: io::Error| format!("could not take a host permit: {e}");
    let dir = pool_dir(env).map_err(error)?;
    let mut last = None;
    let start = Instant::now();
    let mark = Mark::new(&dir, s, now());
    let lock = |file: &str| take(&dir.join(file), &s.id).map_err(|e| error(io::Error::other(e)));
    let mut peers = Peers::default();
    let deadline = start + Duration::from_secs(120);
    while s.signals.pending().is_none() {
        if Instant::now() >= deadline {
            return Err(format!(
                "no host permit came free in 120 s ({} of {count} cores marked busy); held by {}",
                peers.cores,
                peers.blockers(&dir, count)
            ));
        }
        // A contended start gate is itself a wait. Publish a waiter and
        // report it even when the previous starter is suspended in the gate.
        let by = deadline.min(Instant::now() + Duration::from_secs(1));
        let gate = loop {
            let gate = lock("pool.exec-gate.lock")?;
            if gate.is_some() || Instant::now() >= by || s.signals.pending().is_some() {
                break gate;
            }
            thread::sleep(Duration::from_millis(5));
        };
        if s.signals.pending().is_some() || Instant::now() >= deadline {
            continue;
        }
        peers = mark.peers(&dir).map_err(error)?;
        if gate.is_some() && !peers.older && peers.cores < count as f64 {
            for index in 0..count {
                if let Some(db) = lock(&format!("pool.{index}.lock"))? {
                    let cores = (count / 2).max(1) as f64;
                    let mut tree = Tree::default();
                    tree.read();
                    mark.publish(Some(index), cores).map_err(error)?;
                    return Ok(Permit {
                        mark,
                        _db: db,
                        tree,
                        index,
                        slots: count,
                        cores,
                        refreshed: Instant::now(),
                    });
                }
            }
        }
        mark.publish(None, 0.).map_err(error)?;
        drop(gate);
        if last.is_none_or(|t: Instant| t.elapsed() >= Duration::from_secs(15)) {
            let _ = writeln!(
                io.stderr,
                "squeal {}: waiting for a host permit: {} of {count} cores marked busy; waited {} s of 120 s; held by {}",
                s.name,
                peers.cores,
                start.elapsed().as_secs_f64().round(),
                peers.blockers(&dir, count)
            );
            last = Some(Instant::now());
        }
        let by = deadline.min(Instant::now() + Duration::from_secs(2));
        while Instant::now() < by && s.signals.pending().is_none() {
            thread::sleep(Duration::from_millis(20));
        }
    }
    Err("stopped".into())
}

fn take_probe(path: &Path) -> rusqlite::Result<bool> {
    let db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    db.busy_timeout(Duration::ZERO)?;
    db.execute_batch("BEGIN EXCLUSIVE; ROLLBACK")?;
    Ok(true)
}
