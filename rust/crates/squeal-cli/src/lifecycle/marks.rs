use super::{Io, Repo, Result, SOCKET, command, now, stat, store};
use squeal_daemon::{hook_presence, launch::ServerGuard, scratch::Scratch, writer::Writers};
use squeal_json::{Value, object};
use squeal_presence::host::{HarnessProcess, harness_gone, pid_namespace};
use std::{
    fs,
    io::Write,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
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
fn edit(repo: &Repo, new: Option<Value>) -> Result<bool> {
    let path = mark_path(repo);
    if new.is_none() && stat(&path)?.is_none() {
        return Ok(false);
    }
    fs::create_dir_all(path.parent().unwrap())?;
    let _guard = store::lock(&path.with_extension("stopped.lock"), true, SOCKET)?;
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
fn legacy_until(repo: &Repo) -> bool {
    repo.db()
        .ok()
        .flatten()
        .and_then(|db| store::json(&db, &repo.key("daemon-stopped")).ok())
        .is_some_and(|v| v["untilStart"].as_bool() == Some(true))
}
pub(super) fn leave(repo: &Repo, tree: Option<String>, until: bool, at: i64) -> Result<bool> {
    if !repo.dir.join("store.sqlite").try_exists()? {
        if !until || !repo.root.join("squeal.config.json").is_file() {
            return Ok(until);
        }
        let scratch = Scratch::ensure_live(&repo.root)?;
        let _owner = ServerGuard::acquire(&scratch)?;
        Writers::open(&scratch)?.close()?;
    }
    let mut mark = object! {"at"=>at,"tree"=>tree};
    if until && let Value::Object(o) = &mut mark {
        o.insert("untilStart", true);
    }
    edit(repo, Some(mark))
}

pub(super) fn clear(repo: &Repo, io: &mut Io<'_>) -> Result<()> {
    let again = format!("nothing started: run `{} start` again", command(io));
    let clear = || -> Result<()> {
        edit(repo, None)?;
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
