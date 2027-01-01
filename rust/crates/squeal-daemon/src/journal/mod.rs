//! One disposable owner. On error retire, then start with a fresh registration.
mod batch;
pub(crate) mod coverage;
mod install;
mod kept;
mod linked;
mod owed;
use crate::registration::{
    CoverageStats,
    coverage::{Mapper, Saved},
};
pub(crate) mod queue;
mod shared;
pub use queue::fence;

use crate::{
    inventory::{
        self,
        replay::{History, ReplayStats},
        sweep::Sweep,
    },
    ledger, results,
    scratch::{Scratch, Start},
    writer::{self, Job, Priority, Writer},
};
use batch::Pending;
use queue::{Request, Step};
use squeal_engine::assembly::{Registration, Seed, WorktreeEngine};
use squeal_json::Value;
use squeal_store::{StoreKind, layout, repos::TestFileRef};
use std::{
    cell::RefCell,
    io,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

/// Writer state only. A committed transition is history, not a freshness proof.
pub enum Progress {
    Idle,
    Pending,
    Committed(Vec<results::Notification>),
}

pub struct Journal {
    scratch: Scratch,
    writer: Writer,
    incarnation: Arc<str>,
    engine: WorktreeEngine,
    cursor: ledger::Cursor,
    stamp: u64,
    origin: Arc<()>,
    replay: ReplayStats,
    made: RefCell<inventory::made::Made>,
    checked: Option<u64>,
    reader: writer::reader::Reader,
    /// The runs of the engine's results as a JSON list, until a result moves.
    runs: Option<String>,
    /// The imports that the engine's results take into account.
    imports: Option<results::Mark>,
    taken: u64,
    pending: Option<Pending>,
    code: Option<coverage::Saving>,
    pub(crate) mapper: Mapper,
    pub(crate) first_result: Arc<std::sync::OnceLock<std::time::Instant>>,
    bundle: std::path::PathBuf,
    local_save: Option<Request<()>>,
    /// Walks that the last inventory left without a reader.
    sweep: Option<Request<Option<Sweep>>>,
    linked: linked::Linked,
    logged_loss: Option<String>,
    /// This start left a row that the first saved look at the disk takes away.
    unlooked: bool,
    /// Whether this worktree has a durable install wait to clear.
    awaiting_install: bool,
    pub(crate) saved_records: Arc<Saved>,
    failed: bool,
    /// Files whose keys a newer write took before `Write::Kept` came.
    left: Vec<TestFileRef>,
}

fn main_snapshot<T>(
    scratch: &Scratch,
    read: impl FnOnce(&rusqlite::Transaction<'_>) -> rusqlite::Result<T>,
) -> io::Result<T> {
    let deadline = Instant::now() + Duration::from_secs(5);
    #[cfg(test)]
    tests::SNAPSHOTS.set(tests::SNAPSHOTS.get() + 1);
    writer::pinned(scratch, StoreKind::Main, Some(deadline), read)
}

impl Journal {
    /// No other producer for this root. Supply this scratch clone's main writer.
    pub fn start(
        scratch: &Scratch,
        writer: &Writer,
        mut reg: Registration,
        now: u64,
        at: i64,
    ) -> io::Result<Self> {
        let root = reg.env.root();
        scratch.validate_root(root)?;
        let common = layout::resolve_common_dir(root)?
            .ok_or_else(|| io::Error::other("no common dir for journal"))?;
        let main = common == root.join(".git");
        let common = common
            .into_os_string()
            .into_string()
            .map_err(|_| io::Error::other("non-UTF8 common dir"))?;
        let root = root
            .to_str()
            .ok_or_else(|| io::Error::other("non-UTF8 journal root"))?
            .to_owned();
        let id = layout::worktree_id_of_real_path(&root);
        let wt = id.clone();
        let mut start = Start::new(scratch, Some(&wt));
        fence(writer, &id)?;
        start.done("waiting for earlier writes of the worktree");
        let expected = scratch.database(StoreKind::Main)?;
        let owner = reg.incarnation.clone();
        let register = Job::new(id, Priority::Ledger, move |tx| {
            // Validate the injected writer too, before even registering a root.
            if tx.path().map(Path::new) != Some(expected.as_path()) {
                return Err(rusqlite::Error::InvalidPath(expected.clone()));
            }
            // 032-393: the serving registration's own time. Written first, so
            // any later failure in this job rolls it back with the rest.
            ledger::serving(tx, &squeal_keys::files::worktree_id(&root))?;
            let known = squeal_keys::files::worktree_id(&root);
            let installs = ledger::unlooked::installs(tx, &known)?;
            let folders = ledger::unlooked::folders(tx, &known)?;
            let id = ledger::register(tx, &root, &common, main, at)?;
            // A predecessor may have died while held. Only our own first
            // comparison may publish a hold, even at the same revision.
            tx.execute("DELETE FROM meta WHERE key=?", [format!("merge-hold:{id}")])?;
            // A killed owner cannot withdraw its last ps display.
            tx.execute("DELETE FROM meta WHERE key=?", [format!("claim-wait:{id}")])?;
            let owed = results::owe_legacy(tx, &id)?;
            let unlooked = ledger::unlooked::owe(tx, &id, &owner, owed)?;
            let awaiting_install = install::waiting(tx, &id)?;
            Ok((id, owed, unlooked, (installs, folders), awaiting_install))
        })
        // The worktrees row and all markers above belong to this root.
        // Forget its predecessor, not the proof of every served neighbour.
        .declared(|| writer::Effect::Worktree);
        let (id, owed, unlooked, (installs, folders), awaiting_install) =
            Request::new(register).wait(writer)?;
        start.done("recording the worktree");
        if owed {
            results::copy_legacy(writer, &id)?;
            start.done("copying the results of the stable release");
        }
        let mut replay = ReplayStats::default();
        let mut read = || {
            main_snapshot(scratch, |tx| {
                let ledger = ledger::load(tx, &id)?;
                let history = History::at(tx);
                let shared = history.full(tx, inventory::stamp(tx)?, "start", &mut replay)?;
                let (known, unproved) = results::load_with(tx, &id)?;
                let seed = Seed {
                    revision: ledger.revision,
                    rows: ledger.rows,
                    exact: ledger.exact,
                    known,
                    ..Default::default()
                };
                let owed = owed::load(tx, &id)?;
                let unanswered = ledger::unanswered::load(tx, &id, !owed.is_empty())?;
                let others = "SELECT EXISTS(SELECT 1 FROM worktrees WHERE id<>?)";
                let others: bool = tx.query_row(others, [&id], |r| r.get(0))?;
                Ok((
                    seed,
                    unproved,
                    ledger.cursor,
                    shared,
                    history.origin.clone(),
                    owed,
                    unanswered,
                    results::again::owed(tx, &id)?,
                    !others,
                    linked::load(tx, &id)?,
                ))
            })
        };
        let mut found = read()?;
        if shared::forget_made_up(writer, &id, &reg.incarnation, &found.3)? {
            start.done("forgetting the names of old temporary folders");
            found = read()?;
        }
        let (mut seed, unproved, cursor, shared, origin, owed, unanswered, looks, alone, linked) =
            found;
        start.done("reading what is recorded");
        if let Some(f) = unproved.first() {
            let (n, f) = (unproved.len(), f.id());
            let text = "stored results without a matching proof; unverified until their next run";
            scratch.log(&id, &format!("{n} {text}; first: {f}"));
        }
        // results::load verified the witness against this root's own state
        // rows. Keep its original producer, not a second local attribution.
        let inherited = seed
            .known
            .extract_if(.., |(_, k)| k.run.worktree != id)
            .collect();
        let incarnation = Arc::from(reg.incarnation.as_str());
        let bundle = reg.cli.clone();
        // The checkout of a commit is made again after a stop. Only a run that
        // a command asks for since then counts, and it would join this one.
        let looks = if reg.commit_tree { vec![] } else { looks };
        let (log, worktree) = (scratch.clone(), id.clone());
        reg.log_host = Arc::new(move |text| log.log(&worktree, text));
        let mut engine =
            WorktreeEngine::start_shared(reg, seed, now, shared.observed.as_ref(), &shared.globs)?;
        let stamp = shared.stamp;
        drop(shared);
        engine.restore_inherited(inherited)?;
        if alone {
            engine.alone();
        }
        engine.owe(owed);
        engine.made_with(installs, folders);
        engine.unanswered(unanswered)?;
        engine.owe_second_looks(looks);
        let mut journal = Self {
            scratch: scratch.clone(),
            writer: writer.clone(),
            incarnation,
            engine,
            cursor,
            stamp,
            origin,
            replay,
            made: Default::default(),
            checked: None,
            reader: Default::default(),
            runs: None,
            imports: None,
            taken: 0,
            pending: None,
            code: None,
            bundle,
            mapper: Mapper::default(),
            first_result: Default::default(),
            local_save: None,
            sweep: None,
            linked,
            logged_loss: None,
            unlooked,
            awaiting_install,
            saved_records: Arc::default(),
            failed: false,
            left: vec![],
        };
        journal.sync_shared()?;
        start.done("the engine");
        Ok(journal)
    }

    /// Account for a confirmed Code-side commit. The writer notifies peers
    /// independently of whether this journal survives to receive the reply.
    pub fn notify_coverage_committed(&mut self) {
        self.mapper.committed();
    }

    pub fn engine(&self) -> &WorktreeEngine {
        &self.engine
    }
    /// The clone's count of imports when the engine last took them over.
    pub(crate) fn imports_seen(&self) -> u64 {
        self.taken
    }
    /// Drive and control only. Never swap engines or acknowledge outside the journal.
    pub fn engine_mut(&mut self) -> &mut WorktreeEngine {
        &mut self.engine
    }

    /// One line in the daemon's log for each new reason why the engine dropped
    /// a run or a runner (032-573).
    pub(crate) fn log_loss(&mut self) {
        let loss = self.engine.control().last_loss;
        if loss == self.logged_loss.as_deref() {
            return;
        }
        if let Some(why) = loss {
            let text = format!("a run or a runner was dropped: {why}");
            self.scratch.log(self.engine.worktree(), &text);
        }
        self.logged_loss = loss.map(str::to_owned);
    }

    /// Advance one submission or reply. Keep polling while the engine is pending.
    pub fn poll(&mut self, at: i64) -> io::Result<Progress> {
        self.poll_attributed(at, |_| None)
    }

    /// Attribute at capture, once per result token. A rollback retries the
    /// same captured batch, even if its checkpoint has since been abandoned.
    pub(crate) fn poll_attributed(
        &mut self,
        at: i64,
        checkpoint: impl FnOnce(&WorktreeEngine) -> Option<String>,
    ) -> io::Result<Progress> {
        if self.failed {
            return Err(io::Error::other("journal needs recovery"));
        }
        self.poll_local();
        self.poll_sweep();
        self.linked.poll(&self.engine, &self.writer);
        let result = self.advance(at, checkpoint);
        self.failed = result.is_err();
        result
    }

    fn advance(
        &mut self,
        at: i64,
        checkpoint: impl FnOnce(&WorktreeEngine) -> Option<String>,
    ) -> io::Result<Progress> {
        if let Some(saving) = self.code.take() {
            return self.save_coverage(saving);
        }
        let pending = match (self.pending.take(), self.engine.pending()) {
            (None, None) => return Ok(Progress::Idle),
            (None, Some((token, write))) => self.capture(token, write, at, checkpoint)?,
            (Some(p), Some((token, _)))
                if p.incarnation == self.incarnation && p.token == token =>
            {
                p
            }
            _ => return Err(io::Error::other("journal incarnation or token mismatch")),
        };
        // The one-shot ticket is private to this (incarnation, token), even across retries.
        let commit = match pending.request.poll(&self.writer)? {
            Step::Pending(request) => {
                self.pending = Some(Pending { request, ..pending });
                return Ok(Progress::Pending);
            }
            Step::Committed(commit) => commit,
        };
        if let (Some(from), Some(parts)) = (commit.part, &pending.parts) {
            // The lock was free in between. No key names these rows yet, and
            // an edit since the capture waits in the engine as ever.
            let request = Request::new(parts(from));
            self.pending = Some(Pending { request, ..pending });
            return Ok(Progress::Pending);
        }
        if let Some(archive) = pending.archive {
            let path = archive.path().to_owned();
            if let Err(e) = archive.finish() {
                eprintln!("squeal: saving output in {}: {e}", path.display());
            }
        }
        self.mapper.enqueue(&mut self.engine);
        if let Some(job) = self.coverage_job()
            && let Some(writer) = self.writer.code()
        {
            return self.save_coverage(coverage::Saving {
                token: pending.token,
                writer,
                request: Request::new(job),
                commit,
            });
        }
        self.committed(pending.token, commit)
    }
    fn committed(&mut self, token: u64, commit: batch::Commit) -> io::Result<Progress> {
        self.engine.ack_with_retained(token, commit.retained)?;
        self.engine.owe_second_looks(commit.looks);
        self.runs = None;
        if let Some(cursor) = commit.cursor {
            self.cursor = cursor;
        }
        if let Some(waiting) = commit.awaiting_install {
            self.awaiting_install = waiting;
        }
        if let Some(growth) = commit.growth
            && growth.before == self.stamp
        {
            self.stamp = growth.after;
        }
        self.unlooked &= !commit.looked;
        match commit.left {
            None => (),
            Some(kept::Left::Newer(files)) => self.left = files,
            Some(kept::Left::Moved(files)) => self.engine.restore_keys(&files, false)?,
        }
        // A later point lookup must not interrupt a project scan. Unchecked
        // candidates stay in the mirror for the next publication.
        if let Some(sweep) = commit.sweep
            && (self.sweep.is_none() || sweep.is_whole())
        {
            self.sweep = Some(Request::new(sweep.job(self.engine.worktree())));
        }
        self.refresh_shared()?;
        Ok(Progress::Committed(commit.notifications))
    }

    /// Nothing waits for it, and the next inventory sweeps again.
    fn poll_sweep(&mut self) {
        let Some(request) = self.sweep.take() else {
            return;
        };
        self.sweep = match request.poll(&self.writer) {
            Ok(Step::Pending(request)) => Some(request),
            Ok(Step::Committed(next)) => next.map(|s| Request::new(s.job(self.engine.worktree()))),
            Err(e) => {
                eprintln!("sweep for {}: {e}", self.engine.worktree());
                None
            }
        };
    }

    /// Use the real store for lookup in a journal without a registration owner.
    #[cfg(feature = "dev-harness")]
    pub fn enable_result_lookup(&mut self) {
        let scratch = self.scratch.clone();
        let id = self.engine.worktree().to_owned();
        self.engine.dormant_results(move |files| {
            writer::snapshot(&scratch, StoreKind::Main, |tx| {
                results::dormant::lookup(tx, &id, files)
            })
        });
        let scratch = self.scratch.clone();
        self.engine.committed(move |env, commit, names| {
            results::at_commit::blobs(&scratch, env, commit, names)
        });
    }

    #[cfg(feature = "dev-harness")]
    pub fn replay_stats(&self) -> &ReplayStats {
        &self.replay
    }

    /// How many path names and import graphs the captures of inventories made.
    #[cfg(feature = "dev-harness")]
    pub fn made(&self) -> (usize, usize) {
        self.made.borrow().counts
    }

    /// Before steps without a pending write. True means drive reconciliation again.
    pub fn sync_shared(&mut self) -> io::Result<bool> {
        self.sync(false)
    }

    /// Force a fresh snapshot at a reply boundary, even when the writer is idle.
    pub fn refresh_shared(&mut self) -> io::Result<bool> {
        self.sync(true)
    }

    fn sync(&mut self, force: bool) -> io::Result<bool> {
        if self.failed {
            return Err(io::Error::other("journal needs recovery"));
        }
        if self.engine.pending().is_some() {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "sync after journal ack",
            ));
        }
        let result = self.check_shared(force);
        self.failed = result.is_err();
        result
    }

    fn check_shared(&mut self, force: bool) -> io::Result<bool> {
        // The reader can re-key an existing import without changing its id or time.
        let taken = self
            .writer
            .stored()
            .imports
            .load(std::sync::atomic::Ordering::Acquire);
        let new = taken != self.taken;
        let force = force || new;
        // Only cache an idle *pre-read* watermark. A job that commits during the
        // read has a higher submission count, even before its commit is counted.
        let stats = self.writer.stats();
        if stats.closed {
            return Err(io::Error::other("journal writer closed"));
        }
        let watermark = (!stats.active && stats.depth == 0).then_some(stats.submitted);
        if !force && watermark.is_some() && self.checked == watermark {
            return Ok(false);
        }
        // A forced refresh reads a snapshot, whatever this connection says.
        if !force && self.reader.still(self.stamp) {
            self.checked = watermark;
            return Ok(false);
        }
        let runs = self.runs.take().unwrap_or_else(|| {
            let runs = self.engine.result_runs().into_iter();
            squeal_json::to_string(&Value::Array(runs.map(Value::from).collect()))
        });
        let (schema, lost, imports, shared) = main_snapshot(&self.scratch, |tx| {
            let schema = writer::reader::schema(tx)?;
            let lost = results::lost(tx, &runs)?;
            let imports = results::mark(tx)?;
            let imported = new || self.imports.is_some_and(|seen| seen != imports);
            let stamp = inventory::stamp(tx)?;
            let history = History::at(tx);
            let follows = !imported && Arc::ptr_eq(&self.origin, &history.origin);
            if stamp == self.stamp && follows {
                return Ok((schema, lost, imports, None));
            }
            let restore = shared::withdrawn_since(tx, self.engine.worktree(), self.stamp)?;
            let steps = if imported {
                Err("import")
            } else if !follows {
                Err("discontinuity")
            } else {
                history.since(self.stamp, stamp)
            };
            let (reports, replayed) = match steps {
                Ok(reports) => (reports, true),
                Err(why) => (vec![history.full(tx, stamp, why, &mut self.replay)?], false),
            };
            let candidate = imported && shared::candidate(tx, &self.engine)?;
            Ok((
                schema,
                lost,
                imports,
                Some((
                    stamp,
                    history.origin.clone(),
                    reports,
                    replayed,
                    restore,
                    candidate,
                )),
            ))
        })?;
        self.reader.validated(&self.scratch, schema);
        self.checked = watermark;
        let lost = if lost.is_empty() {
            self.runs = Some(runs);
            false
        } else {
            self.engine.lost_runs(&lost)?
        };
        self.taken = taken;
        let imported = (self.imports.replace(imports)).is_some_and(|seen| seen != imports) || new;
        let Some((stamp, origin, reports, replayed, restore, candidate)) = shared else {
            return Ok(lost);
        };
        if stamp < self.stamp {
            return Err(io::Error::other("journal growth stamp regressed"));
        }
        let news = reports.iter();
        let news = news.map(|s| (s.observed.as_ref(), s.globs.as_slice()));
        let news: Vec<_> = news.collect();
        // Those that `kept.rs` left without a key are among the withdrawn.
        let left = std::mem::take(&mut self.left);
        let restore = match (restore, left.is_empty()) {
            (restore, true) => restore,
            (restore, false) => Some(restore.into_iter().flatten().chain(left).collect()),
        };
        let changed = self.engine.take_news(&news, restore.as_deref(), imported)?;
        if replayed {
            reports.iter().for_each(|_| self.replay.applied());
        }
        self.stamp = stamp;
        self.origin = origin;
        // A learned list can give a miss a *different* key. Only an unchanged
        // inventory may use a negative result at the pre-merge keys.
        let look = imported
            && (changed || restore.is_some() || lost || candidate)
            && self.engine.look_again(changed)?;
        Ok(lost || changed || restore.is_some() || look)
    }

    /// No write is under way, and the shared inputs are read for as long as
    /// the writer gets no new job. It rings the owner's bell after each.
    pub(crate) fn still(&self) -> bool {
        !self.failed
            && self.pending.is_none()
            && self.code.is_none()
            && self.local_save.is_none()
            && self.sweep.is_none()
            && self.linked.job.is_none()
            && !self.mapper.stats.pending
            && self.checked.is_some()
    }

    /// A displaced engine gives up its watch. Even with no current results,
    /// ask for a new comparison on return. The next owner's first pass owns
    /// the same row as on a restart (032-1051).
    pub(crate) fn owe_look(&self) -> io::Result<()> {
        let id = self.engine.worktree().to_owned();
        let owner = self.incarnation.clone();
        let job = Job::new(id.clone(), Priority::Ledger, move |tx| {
            ledger::unlooked::owe(tx, &id, &owner, true)
        })
        .no_observations();
        Request::new(job).wait(&self.writer).map(drop)
    }

    /// Consume every retry and ticket before fencing. Only Ok proves safe teardown.
    pub fn retire(self) -> io::Result<()> {
        self.retire_in_parts(|_| ())
    }

    /// `done` hears each part at its end.
    pub(crate) fn retire_in_parts(self, mut done: impl FnMut(&str)) -> io::Result<()> {
        let id = self.engine.worktree().to_owned();
        #[cfg(feature = "dev-harness")]
        self.scratch
            .log(&id, &format!("shared replay: {:?}", self.replay));
        drop(self.pending);
        // 032-394: never skip shutdown or the fence when the handover fails.
        let handed = owed::hand_over(
            &self.writer,
            &id,
            self.engine.handover(),
            self.engine.scheduled(),
        );
        let stopped = self.engine.shutdown_in_parts(&mut done);
        fence(&self.writer, &id)?;
        done("waiting for its last writes to store.sqlite");
        stopped.and(handed.map(drop))
    }
}

#[cfg(test)]
mod tests;
