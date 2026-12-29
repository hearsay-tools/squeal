//! Stable's one full check per day and clone (011-226/375). Take the same
//! claim after serving. Neither the check nor waiting for idle delays Ready.
use super::{Cleaner, Effect, Job, Main, Priority, Relaxed, hooks};
use crate::writer::{recovery, snapshot};
use rusqlite::{Connection, ErrorCode, OpenFlags, OptionalExtension, Result, params};
use squeal_json::{object, parse, to_string};
use squeal_presence::host::{
    HarnessProcess, harness_gone, pid_namespace, pid_runs, read_proc_stat,
};
use std::{
    io,
    path::Path,
    thread,
    time::{Duration, Instant},
};

const DAY: i64 = 86_400_000;
const LIMIT: Duration = Duration::from_secs(3);
const LAST: &str = "store.full-check";
const HOLDER: &str = "store.full-check.holder";

type Claim = [Option<String>; 2];
fn claim(db: &Connection) -> Result<Claim> {
    let get = |key| {
        db.query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0))
            .optional()
    };
    Ok([get(LAST)?, get(HOLDER)?])
}

fn owner(at: i64) -> String {
    let pid = std::process::id();
    let start = read_proc_stat(&pid.to_string())
        .ok()
        .flatten()
        .map(|s| s.start_time as i64);
    let ns = start.and_then(|_| pid_namespace());
    let process = object! {"pid"=>i64::from(pid),"startTime"=>start,"pidNamespace"=>ns};
    to_string(&object! {"at" => at, "process" => process})
}

fn abandoned([last, holder]: &Claim) -> bool {
    let Some(value) = holder.as_ref().and_then(|s| parse(s).ok()) else {
        return false;
    };
    let Some(at) = value["at"].as_i64() else {
        return false;
    };
    let proc = &value["process"];
    let Some(pid) = proc["pid"].as_i64() else {
        return false;
    };
    if last.as_ref() != Some(&at.to_string()) || !(1..=i64::from(i32::MAX)).contains(&pid) {
        return false;
    }
    if proc["startTime"].as_i64().is_some() && proc["pidNamespace"].as_str().is_some() {
        harness_gone(
            &HarnessProcess {
                pid,
                record: proc.clone(),
            },
            pid_namespace().as_deref(),
        )
    } else {
        !pid_runs(pid)
    }
}

impl Cleaner<'_> {
    // Check liveness outside the write transaction, then compare both rows
    // under the lock. Never settle a successor's claim.
    fn change(&self, from: Claim, to: Claim) -> io::Result<bool> {
        let job = Job::new("full-check", Priority::Prune, move |tx| {
            if claim(tx)? != from {
                return Ok(false);
            }
            for ((key, value), old) in [LAST, HOLDER].into_iter().zip(&to).zip(&from) {
                if value == old {
                    continue;
                }
                if let Some(value) = value {
                    tx.execute(
                        "INSERT INTO meta VALUES (?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                        params![key, value],
                    )?;
                } else {
                    tx.execute("DELETE FROM meta WHERE key=?", [key])?;
                }
            }
            Ok(true)
        });
        self.write(Main, job.declared(Effect::no_result))
    }

    pub(super) fn daily(&mut self) -> io::Result<()> {
        self.moment()?;
        let scratch = &self.service.scratch;
        let at = hooks::now().map_err(|_| io::Error::other("clock"))?;
        let before = snapshot(scratch, Main, |tx| claim(tx))?;
        let last = before[0].as_ref().and_then(|s| s.parse::<i64>().ok());
        let orphan = abandoned(&before);
        if !orphan && last.is_some_and(|t| (0..DAY).contains(&at.saturating_sub(t))) {
            return Ok(());
        }
        let path = scratch.database(Main)?;
        let held = [Some(at.to_string()), Some(owner(at))];
        self.way.edit.store(false, Relaxed);
        if !self.service.registry.lock().unwrap().rests()
            || !self.change(before.clone(), held.clone())?
        {
            return Ok(());
        }
        let way = self.way.clone();
        let checked = thread::Builder::new()
            .name("full-check".into())
            .spawn(move || {
                lower()?;
                check(&path, move || {
                    way.stop.load(Relaxed) || way.edit.load(Relaxed)
                })
            })
            .and_then(|child| {
                child
                    .join()
                    .map_err(|_| io::Error::other("check panicked"))?
            })
            .and_then(|problem| {
                if let Some(message) = problem {
                    let marked = recovery::mark(scratch, at, &message);
                    eprintln!("store integrity check: {message}; stopping before recovery");
                    self.service.registry.lock().unwrap().stop();
                    marked?;
                }
                Ok(())
            });
        let keep = if checked.is_ok() {
            held[0].clone()
        } else if orphan {
            None
        } else {
            before[0].clone()
        };
        self.change(held, [keep, None])?;
        checked
    }
}

// Linux nice is per thread. Never lower the daemon's serving threads.
fn lower() -> io::Result<()> {
    #[cfg(target_os = "linux")]
    rustix::process::setpriority_process(
        None,
        rustix::process::getpriority_process(None)?.max(10),
    )?;
    #[cfg(target_os = "macos")]
    {
        // SAFETY: integer-only API. With PRIO_DARWIN_THREAD, zero is this thread.
        #[allow(unsafe_code)]
        if unsafe { libc::setpriority(libc::PRIO_DARWIN_THREAD, 0, libc::PRIO_DARWIN_BG) } != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

fn check(path: &Path, cancel: impl Fn() -> bool + Send + 'static) -> io::Result<Option<String>> {
    let start = Instant::now();
    let halt = move || cancel() || start.elapsed() >= LIMIT;
    if halt() {
        return Err(io::ErrorKind::Interrupted.into());
    }
    let read = || -> Result<Option<String>> {
        let mut db = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        db.busy_timeout(Duration::ZERO)?;
        db.progress_handler(1000, Some(halt))?;
        let mut stmt = db.prepare("PRAGMA integrity_check(10)")?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>>>()?;
        if rows.is_empty() {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        Ok((rows != ["ok"]).then(|| rows.join("; ")))
    };
    match read() {
        Err(e)
            if matches!(
                e.sqlite_error_code(),
                Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
            ) =>
        {
            Ok(Some(e.to_string()))
        }
        Err(e) if e.sqlite_error_code() == Some(ErrorCode::OperationInterrupted) => {
            Err(io::ErrorKind::Interrupted.into())
        }
        result => result.map_err(io::Error::other),
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::faults::Fixture;
    use super::*;

    #[test]
    fn interruption_during_the_sqlite_walk_is_not_a_fault_and_leaves_no_reader() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().canonicalize().unwrap().join("check.sqlite");
        let db = Connection::open(&file).unwrap();
        db.execute_batch(
            "PRAGMA journal_mode=WAL; CREATE TABLE t(k PRIMARY KEY);
            WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<4000)
            INSERT INTO t SELECT i FROM n",
        )
        .unwrap();
        let calls = std::sync::atomic::AtomicUsize::new(0);
        let e = check(&file, move || calls.fetch_add(1, Relaxed) > 0).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::Interrupted, "{e:?}");
        assert_eq!(
            db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert!(check(&file, || false).unwrap().is_none());
    }

    #[test]
    fn one_claim_per_clone_across_starts_but_not_for_a_dead_process() {
        let f = Fixture::new();
        let db = Connection::open(f.service.scratch.database(Main).unwrap()).unwrap();
        let at = hooks::now().unwrap() - 1_000;
        let saved = Some(at.to_string());
        let mut cleaner = Cleaner::new(&f.service);
        for holder in [None, Some(owner(at))] {
            let here = [saved.clone(), holder];
            assert!(cleaner.change(claim(&db).unwrap(), here.clone()).unwrap());
            cleaner.daily().unwrap();
            assert_eq!(claim(&db).unwrap(), here);
        }
        let dead = format!(r#"{{"at":{at},"process":{{"pid":2147483647}}}}"#);
        assert!(
            cleaner
                .change(claim(&db).unwrap(), [saved.clone(), Some(dead)])
                .unwrap()
        );
        cleaner.daily().unwrap();
        let [after, holder] = claim(&db).unwrap();
        assert_ne!(after, saved);
        assert!(after.is_some() && holder.is_none());
    }
}
