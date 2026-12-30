use super::{Io, POLL, Repo, Result, SOCKET, command, native, now, stat, store};
use squeal_daemon::{hook_presence, launch::ServerGuard, scratch::Scratch, writer::Writers};
use squeal_json::{Value, object};
use squeal_presence::host::{HarnessProcess, harness_gone, pid_namespace};
use std::{
    fs,
    io::Write,
    ops::ControlFlow::{self, Break, Continue},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    time::Instant,
};

pub(super) fn print(repo: &Repo) -> Option<String> {
    let s = Scratch::open_live(&repo.root).ok()?;
    let settings = crate::daemon::settings(&repo.root).ok()?;
    let env = squeal_worktree::WorktreeEnv::new(
        settings.root,
        std::env::temp_dir(),
        settings.home,
        settings.git,
        None,
        settings.env,
    )
    .ok()?;
    hook_presence::tree_print(&s, &env, Instant::now() + SOCKET)
}
fn mark_path(repo: &Repo) -> std::path::PathBuf {
    repo.lock().with_extension("sqlite.stopped")
}
/// A hard stop excludes new hook registrations before it even reads the
/// tree. Only the open descriptor holds them back: SIGKILL frees it too.
pub(super) fn holding(repo: &Repo) -> Result<Option<fs::File>> {
    if !repo.dir.join("store.sqlite").try_exists()?
        && !repo.root.join("squeal.config.json").is_file()
    {
        return Ok(None);
    }
    let path = mark_path(repo).with_extension("stopping");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path.parent().unwrap())?;
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(&path)?;
    let m = lock.metadata()?;
    if !m.is_file() || m.nlink() != 1 || m.mode() & 0o7777 != 0o600 || m.len() != 0 {
        return Err("unsafe stop lock".into());
    }
    let end = Instant::now() + SOCKET;
    loop {
        match lock.try_lock() {
            Ok(()) => break,
            Err(fs::TryLockError::WouldBlock) if Instant::now() < end => std::thread::sleep(POLL),
            Err(e) => return Err(format!("cannot hold {}: {e}", repo.root.display()).into()),
        }
    }
    Ok(Some(lock))
}
/// Whether a stop that ended this start leaves its mark, which it does once
/// the daemon is gone. The start cleared every earlier one (032-595).
pub(super) fn stopped_since(repo: &Repo) -> bool {
    let end = Instant::now() + SOCKET;
    loop {
        if stat(&mark_path(repo)).is_ok_and(|mark| mark.is_some()) {
            return true;
        }
        if Instant::now() >= end {
            return false;
        }
        std::thread::sleep(POLL);
    }
}
/// `wins` decides under the mark lock whether this edit still applies.
fn edit(
    repo: &Repo,
    new: Option<Value>,
    wins: impl FnOnce(&rusqlite::Connection) -> Result<bool>,
) -> Result<bool> {
    let path = mark_path(repo);
    fs::create_dir_all(path.parent().unwrap())?;
    let guard = store::lock(&path.with_extension("stopped.lock"), true, SOCKET)?;
    if !wins(&guard)? {
        return Ok(false);
    }
    // SQLite serializes with the TS CLI. A live hook compares the same
    // inode under flock, so an edit cannot clear a concurrent replacement.
    let current = if stat(&path)?.is_some() {
        let file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&path)?;
        file.try_lock()?;
        let named = path.symlink_metadata()?;
        let opened = file.metadata()?;
        if !named.is_file()
            || named.nlink() != 1
            || named.len() > 4096
            || (named.dev(), named.ino()) != (opened.dev(), opened.ino())
        {
            return Err("unsafe stop mark".into());
        }
        Some(file)
    } else {
        None
    };
    let Some(mut mark) = new else {
        if current.is_some() {
            fs::remove_file(path)?;
        }
        return Ok(false);
    };
    let prior = current
        .as_ref()
        .and_then(|f| std::io::read_to_string(f).ok())
        .and_then(|s| squeal_json::parse(&s).ok());
    let until = mark["untilStart"].as_bool() == Some(true)
        || prior.is_some_and(|v| v["untilStart"].as_bool() == Some(true))
        || legacy_until(repo);
    if until && let Value::Object(o) = &mut mark {
        o.insert("untilStart", true);
    }
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    tmp.write_all(squeal_json::to_string(&mark).as_bytes())?;
    tmp.persist(path)?;
    Ok(until)
}
/// `run` may launch a daemon without a prior store, but it does not
/// override a hard stop, even if a sibling's clone daemon is alive.
pub(crate) fn until_start(scratch: &Scratch, root: &std::path::Path, end: Instant) -> Result<bool> {
    if let Some(until) = hook_presence::file_until_start(scratch, root)? {
        return Ok(until);
    }
    let repo = Repo::resolve(root.into())?;
    let busy = end.saturating_duration_since(Instant::now()).min(SOCKET);
    let Some(db) = repo.db_within(busy)? else {
        return Ok(false);
    };
    let stop = store::json(&db, &repo.key("daemon-stopped"))?;
    Ok(stop["at"].as_i64().is_some() && stop["untilStart"].as_bool() == Some(true))
}
fn legacy_until(repo: &Repo) -> bool {
    repo.db()
        .ok()
        .flatten()
        .and_then(|db| store::json(&db, &repo.key("daemon-stopped")).ok())
        .is_some_and(|v| v["untilStart"].as_bool() == Some(true))
}
/// 032-542: a start was served by `registration`. It clears the mark of the
/// stop it beat, and records who won for a stop that has yet to write. A mark
/// whose stop ended this very registration came later, and stays.
pub(super) fn served(repo: &Repo, registration: &str) -> Result<()> {
    edit(repo, None, |db| {
        let ours = native::registered(repo)?.is_some_and(|(_, id)| id == registration);
        if ours {
            // The exclusive locking mode keeps the lock past this commit.
            db.execute_batch("CREATE TABLE IF NOT EXISTS served(id INTEGER PRIMARY KEY, v TEXT)")?;
            db.execute("INSERT OR REPLACE INTO served VALUES (1,?)", [registration])?;
            db.execute_batch("COMMIT")?;
        }
        Ok(ours)
    })?;
    Ok(())
}
/// Whether the stop holds until a start. `Break`: a daemon that came after its
/// target serves this root. A plain mark is void then. `--until-start` gives
/// way only to a start (`served`), never to a hook. While nobody can say
/// whether such a daemon serves, the lock is freed and the question put again.
/// Without an answer there is no mark: it could block the hooks of a start.
pub(super) fn leave(
    repo: &Repo,
    tree: Option<String>,
    until: bool,
    at: i64,
    native_end: Option<Instant>,
) -> Result<ControlFlow<String, bool>> {
    if !repo.dir.join("store.sqlite").try_exists()? {
        if !until || !repo.root.join("squeal.config.json").is_file() {
            return Ok(Continue(until));
        }
        let scratch = Scratch::ensure_live(&repo.root)?;
        let _owner = ServerGuard::acquire(&scratch)?;
        Writers::open(&scratch)?.close()?;
    }
    let mut mark = object! {"at"=>at,"tree"=>tree};
    if until && let Value::Object(o) = &mut mark {
        o.insert("untilStart", true);
    }
    let end = Instant::now() + SOCKET * 2;
    let end = native_end.map_or(end, |limit| limit.min(end));
    let mut again = native_end.is_some();
    loop {
        let mut successor = None;
        let mut served = false;
        let mut unknown = None;
        let held = edit(repo, Some(mark.clone()), |db| {
            let (owner, id) = match native::registered(repo) {
                Ok(Some(pair)) => pair,
                Ok(None) if until && native_end.is_some() && !store::free(repo)? => {
                    unknown = Some("worktree lock still held".into());
                    return Ok(false);
                }
                Ok(None) => return Ok(true),
                Err(e) => {
                    unknown = Some(e);
                    return Ok(false);
                }
            };
            served = until
                && db.table_exists(None, "served")?
                && db.query_row(
                    "SELECT EXISTS(SELECT 1 FROM served WHERE v=?)",
                    [&id],
                    |r| r.get(0),
                )?;
            successor = Some((owner, id));
            Ok(until && native_end.is_none() && !served)
        })?;
        if let Some(pair) = successor {
            let why = super::stop::overtaken(repo, until, served);
            if until && !served && again {
                again = false;
                // No SQL lock across Unregister. Check the winner again after it.
                if let Err(e) = native::again(repo, pair, end) {
                    return Ok(Break(format!("{why} ({e})")));
                }
                continue;
            }
            return Ok(Break(why));
        }
        match unknown {
            None => return Ok(Continue(held)),
            Some(e) if Instant::now() >= end => {
                return Err(format!("cannot tell whether a new daemon serves here: {e}").into());
            }
            Some(_) => std::thread::sleep(POLL),
        }
    }
}

pub(super) fn clear(repo: &Repo, io: &mut Io<'_>) -> Result<()> {
    let again = format!("nothing started: run `{} start` again", command(io));
    let clear = || -> Result<()> {
        if stat(&mark_path(repo))?.is_some() {
            edit(repo, None, |_| Ok(true))?;
        }
        let key = repo.key("daemon-stopped");
        if let Some(db) = repo.db()?
            && store::meta(&db, &key)?.is_some()
        {
            repo.change(|db| store::set(db, &key, &Value::Null))?;
        }
        Ok(())
    };
    clear().map_err(|e| format!("could not clear the stop mark: {e}; {again}"))?;
    for line in holds(repo, now(io))
        .map_err(|e| format!("could not end the command holds: {e}; {again}"))?
    {
        writeln!(io.stdout, "{line}")?;
    }
    Ok(())
}
fn holds(repo: &Repo, at: i64) -> Result<Vec<String>> {
    let Some(db) = repo.db()? else {
        return Ok(vec![]);
    };
    let key = repo.key("command-hold");
    let ns = pid_namespace();
    let split = |db: &rusqlite::Connection| -> Result<_> {
        let row = store::json(db, &key)?;
        let mut kept = vec![];
        let mut ended = vec![];
        let mut remote = vec![];
        let mut changed = false;
        if row["v"] != 1 {
            return Ok((false, kept, ended));
        }
        for entry in row["entries"].as_array().into_iter().flatten() {
            if entry["token"].as_str().is_none()
                || entry["since"].as_i64().is_none()
                || entry["until"].as_i64().is_none()
                || !["child", "wrapper"].iter().all(|k| {
                    entry.get(k).is_some_and(|p| {
                        p.is_null() || squeal_ps::model::work::to_harness(p).is_some()
                    })
                })
            {
                continue;
            }
            let Some(cmd) = entry["command"].as_str() else {
                continue;
            };
            let processes: Vec<_> = ["child", "wrapper"]
                .iter()
                .filter_map(|k| {
                    let record = &entry[*k];
                    Some(HarnessProcess {
                        pid: record["pid"].as_i64()?,
                        record: record.clone(),
                    })
                })
                .collect();
            let gone =
                !processes.is_empty() && processes.iter().all(|p| harness_gone(p, ns.as_deref()));
            let pid = processes
                .first()
                .map_or_else(String::new, |p| format!(" (pid {})", p.pid));
            if entry["placement"].as_str() == Some("remote")
                && !gone
                && entry["until"].as_i64().is_some_and(|u| u > at)
            {
                kept.push(entry.clone());
                remote.push(format!("Kept the hold for `{cmd}`{pid}: it runs on remote machine {}; validation resumes when it exits",entry["remoteMachineId"].as_str().unwrap_or("(unrecorded)")));
            } else {
                changed = true;
                if !gone {
                    ended.push(format!(
                        "Ended the hold for `{cmd}`{pid}; the command still runs"
                    ));
                }
            }
        }
        ended.extend(remote);
        Ok((changed, kept, ended))
    };
    let (change, _, lines) = split(&db)?;
    if !change {
        return Ok(lines);
    }
    repo.change(|db| {
        let (changed, kept, lines) = split(db)?;
        if changed {
            let row = if kept.is_empty() {
                Value::Null
            } else {
                object! {"v"=>1,"entries"=>kept}
            };
            store::set(db, &key, &row)?;
        }
        Ok(lines)
    })
}
