//! Consume the shared v1 retry row. The CLI only records intent. Claim by
//! compare-and-swap before admission; never infer completion from an old FAIL.
//!
//! A verdict belongs to one worktree here, so a pass in another one clears no
//! FAIL. A retry is therefore run and ended by the worktree that it was asked
//! in, as long as that one is open and has the file at the retry's key.
//!
//! What runs when it is asked began before the user's repair. So it is no
//! answer, and the retry gets a run of its own after it (032-1046).
//!
//! A wait's request for a file that only a lost machine can answer asks the
//! machine and not for another run here. If that fails, the request ends as
//! `lost`, so the next wait may ask again. A machine that answers and refuses
//! is not lost. `away` says what it was (032-1278).
use super::{Owner, WorktreeEngine, epoch};
use crate::{
    journal::queue::{Request, Step},
    writer::{self, Job, Priority},
};
use rusqlite::{OptionalExtension, Transaction};
use squeal_engine::outcomes::Outcome;
use squeal_json::{Value, object};
use squeal_remote::daemon_lane::Reach;
use squeal_scheduler::Phase;
use squeal_store::{StoreKind, repos::TestFileRef};
use std::{
    collections::{HashMap, HashSet},
    io,
    time::{Duration, Instant},
};

#[derive(Default)]
pub(super) struct Drain {
    next: Option<Instant>,
    write: Option<Request<usize>>,
    active: HashMap<(TestFileRef, String), Active>,
}

struct Active {
    /// Run identity *before* the dispatch, including an inherited failure.
    previous: Option<String>,
    /// Only the machine was asked so far, for no run.
    reaching: bool,
}

impl Drain {
    pub fn nudge(&mut self) {
        self.next = None;
    }
    /// The time to the next read of the shared row, which another process can
    /// write. None: it is due, or a write of ours is under way.
    pub fn wait(&self, owner_reads: bool, now: Instant) -> Option<Duration> {
        if !owner_reads {
            return Some(Duration::MAX);
        }
        let next = self.next.filter(|_| self.write.is_none())?;
        Some(next.saturating_duration_since(now))
    }
    /// The write that a check asks for, without the live store of a daemon.
    #[cfg(test)]
    pub fn claim(&mut self, owner: &Owner, e: &mut WorktreeEngine) -> Option<Request<usize>> {
        self.check(owner, e).unwrap();
        self.write.take()
    }
    #[cfg(test)]
    pub fn read_at(&mut self, at: Instant) {
        self.next = Some(at);
    }
    pub fn tick(&mut self, owner: &Owner, e: &mut WorktreeEngine) {
        if !owner.pool.scratch.is_live() {
            return;
        }
        if let Some(write) = self.write.take() {
            match write.poll(&owner.pool.writer) {
                Ok(Step::Pending(request)) => self.write = Some(request),
                Ok(Step::Committed(_)) => self.nudge(), // reread, even on a lost CAS
                Err(error) => eprintln!("retry record: {error}"),
            }
            return;
        }
        if self.next.is_some_and(|at| Instant::now() < at)
            || !e.control().ready
            || e.control().quiet
        {
            return;
        }
        self.next = Some(Instant::now() + Duration::from_secs(2));
        if let Err(error) = self.check(owner, e) {
            eprintln!("retry check: {error}");
        }
    }

    fn check(&mut self, owner: &Owner, e: &mut WorktreeEngine) -> io::Result<()> {
        let pool = &owner.pool;
        let open: Vec<_> = pool.roots.lock().unwrap().keys().cloned().collect();
        let read = writer::snapshot(&pool.scratch, StoreKind::Main, |tx| {
            let raw: Option<String> = tx
                .query_row(
                    "SELECT value FROM meta WHERE key='retries' AND length(value)<=8388608",
                    [],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(raw) = raw else {
                return Ok(None);
            };
            let theirs = theirs(tx, &raw, &owner.id, &open)?;
            Ok(Some((raw, theirs)))
        })?;
        let Some((old, theirs)) = read else {
            self.active.clear();
            return Ok(());
        };
        let Ok(Value::Array(mut rows)) = squeal_json::parse(&old) else {
            return Ok(());
        };
        let mut pending = HashMap::<_, Vec<_>>::new();
        for (i, row) in rows.iter().enumerate() {
            if row["end"].is_null()
                && !theirs.contains(&i)
                && let Some(file) = TestFileRef::from_json(&row["testFile"])
                && let Some(key) = row["key"].as_str().filter(|s| !s.is_empty())
            {
                pending.entry((file, key.to_owned())).or_default().push(i);
            }
        }
        self.active.retain(|k, _| pending.contains_key(k));
        if pending.is_empty() {
            return Ok(());
        }
        let at = epoch()?;
        let load = squeal_presence::host::host_load();
        let heavy = load.one_minute.is_some_and(|n| n >= load.cpus as f64);
        let (mut dispatch, mut reach) = (Vec::new(), Vec::new());
        let (mut changed, mut waits) = (false, false);
        let view = e.status_view();
        for f in view.files() {
            let key = (TestFileRef::new(f.project, f.path), f.key.to_owned());
            let Some(indices) = pending.remove(&key) else {
                continue;
            };
            let others = indices
                .iter()
                .filter(|&&i| rows[i]["askedIn"] != owner.id.as_str())
                .filter_map(|&i| rows[i]["claim"]["worktreeId"].as_str());
            if others
                .into_iter()
                .any(|id| id != owner.id && open.iter().any(|o| o == id))
            {
                continue;
            }
            let run = f.known.map(|k| k.run.run_id.clone());
            // Without our claim: asked after this retry's run was asked for.
            let (ours, later): (Vec<usize>, Vec<usize>) = (indices.iter().copied())
                .partition(|&i| rows[i]["claim"]["worktreeId"] == owner.id.as_str());
            if ours.is_empty() {
                self.active.remove(&key);
            }
            if let Some(Active { previous, reaching }) = self.active.get(&key) {
                if f.queued {
                    // It has not begun, so it is an answer to them too.
                    for i in later {
                        if let Value::Object(o) = &mut rows[i] {
                            o.insert("claim", object! {"worktreeId"=>&owner.id,"at"=>at});
                            changed = true;
                        }
                    }
                    continue;
                }
                if f.looks_again || matches!(f.phase, Some(Phase::Running(_))) {
                    continue;
                }
                if *reaching {
                    match e.remote().map_or(Reach::Open, |r| r.reach()) {
                        Reach::Trying => continue,
                        Reach::Open if !f.current && previous == &run => {
                            dispatch.push((key, run));
                            continue;
                        }
                        _ => (),
                    }
                }
                let mut end = object! {"outcome"=>"unknown","at"=>at,"worktreeId"=>&owner.id};
                let away = match awaited(e, &key) {
                    None | Some(Reach::Open) => None,
                    Some(Reach::Trying) => {
                        Some((true, "the machine that runs it was not reached".into()))
                    }
                    Some(Reach::Lost(why)) => Some((true, why)),
                    Some(Reach::Refused(why)) => Some((false, why)),
                };
                if let (Some((lost, why)), Value::Object(o)) = (away, &mut end) {
                    o.insert("lost", lost);
                    o.insert("away", why);
                }
                if let Some(k) = f.known.filter(|k| {
                    f.current
                        && previous != &run
                        && k.run.worktree == owner.id
                        && !k.states.is_empty()
                        && k.states.iter().all(|s| s.outcome != Outcome::Unknown)
                }) {
                    let failed = k.states.iter().any(|s| s.outcome == Outcome::Fail);
                    end = object! {"outcome"=>if failed {"failed"}else{"passed"},"at"=>at,"worktreeId"=>&owner.id,"runId"=>&k.run.run_id};
                }
                for i in ours {
                    if let Value::Object(o) = &mut rows[i] {
                        o.insert("end", end.clone());
                        changed = true;
                    }
                }
                continue;
            }
            if e.control().hold_until.is_some() {
                continue;
            }
            let gated = heavy
                && indices.iter().all(|&i| {
                    rows[i]["reason"] == "load"
                        && rows[i]["noResult"].as_bool() != Some(true)
                        && at.saturating_sub(rows[i]["gateClosedAt"].as_i64().unwrap_or(at))
                            < 600_000
                });
            let mut claimed = true;
            for &i in &indices {
                let row = &mut rows[i];
                if gated {
                    if row["gateClosedAt"].is_null()
                        && let Value::Object(o) = row
                    {
                        o.insert("gateClosedAt", at);
                        changed = true;
                    }
                } else if row["claim"]["worktreeId"] != owner.id.as_str()
                    && let Value::Object(o) = row
                {
                    claimed = false;
                    o.insert("claim", object! {"worktreeId"=>&owner.id,"at"=>at});
                    changed = true;
                }
            }
            // A file without a result has no failure to repair: its run counts.
            let answers = |&i: &usize| rows[i]["noResult"].as_bool() == Some(true);
            let wait = |&i: &usize| rows[i]["wait"].as_bool() == Some(true);
            let runs = !f.queued && matches!(f.phase, Some(Phase::Running(_)));
            if runs && !indices.iter().all(answers) {
                waits = true;
            } else if claimed && !gated {
                let idle = f.phase.is_none_or(|p| p == Phase::Unknown);
                let away = || awaited(e, &key).is_some_and(|at| !matches!(at, Reach::Refused(_)));
                if idle && indices.iter().all(wait) && away() {
                    reach.push((key, run));
                } else {
                    dispatch.push((key, run));
                }
            }
        }
        // Only absent or re-keyed pairs remain. The durable claim may
        // predate this registration, so active alone cannot identify them.
        for (departed, indices) in pending {
            self.active.remove(&departed);
            for i in indices {
                if rows[i]["claim"]["worktreeId"] == owner.id.as_str()
                    && let Value::Object(row) = &mut rows[i]
                {
                    row.insert("claim", Value::Null);
                    changed = true;
                }
            }
        }
        if changed {
            let next = squeal_json::to_string(&Value::Array(rows));
            let claim = Job::new(owner.id.clone(), Priority::Ledger, move |tx| {
                tx.execute(
                    "UPDATE meta SET value=?1 WHERE key='retries' AND value=?2",
                    [&next, &old],
                )
            });
            self.write = Some(Request::new(claim.no_observations()));
            return Ok(()); // dispatch only from a fresh read after the CAS
        }
        if !dispatch.is_empty() {
            let files: Vec<_> = dispatch.iter().map(|((f, _), _)| f.clone()).collect();
            e.request_live_forced(&files)?;
            self.active.extend(active(dispatch, false));
        }
        if !reach.is_empty() {
            if let Some(remote) = e.remote() {
                remote.reach_now();
            }
            self.active.extend(active(reach, true));
        }
        if waits || !self.active.is_empty() {
            self.next = Some(Instant::now() + Duration::from_millis(100));
        }
        Ok(())
    }
}

/// What the machine that has the last word on this file did at the last try.
fn awaited(e: &WorktreeEngine, (file, key): &(TestFileRef, String)) -> Option<Reach> {
    let remote = e.remote().filter(|_| e.awaits_machine(file, key))?;
    Some(remote.reach())
}

fn active(
    asked: Vec<((TestFileRef, String), Option<String>)>,
    reaching: bool,
) -> impl Iterator<Item = ((TestFileRef, String), Active)> {
    let one = move |previous| Active { previous, reaching };
    asked.into_iter().map(move |(key, run)| (key, one(run)))
}

/// The pending rows that another open worktree runs itself: it asked, and has
/// the file at that key. One that has closed or moved on leaves its row to
/// whoever is at the key.
fn theirs(
    tx: &Transaction<'_>,
    raw: &str,
    me: &str,
    open: &[String],
) -> rusqlite::Result<HashSet<usize>> {
    let mut found = HashSet::new();
    let Ok(Value::Array(rows)) = squeal_json::parse(raw) else {
        return Ok(found);
    };
    for (i, row) in rows.iter().enumerate() {
        if row["end"].is_null()
            && let Some(asker) = row["askedIn"].as_str()
            && asker != me
            && open.iter().any(|id| id == asker)
            && let Some(file) = TestFileRef::from_json(&row["testFile"])
            && let Some(key) = row["key"].as_str()
            && tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM test_file_keys
                 WHERE worktree_id=? AND project=? AND path=? AND key=?)",
                (asker, &file.project, &file.path, key),
                |r| r.get(0),
            )?
        {
            found.insert(i);
        }
    }
    Ok(found)
}
