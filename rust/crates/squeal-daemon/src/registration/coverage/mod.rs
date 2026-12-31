//! A registration owns at most one Node helper. It works only on committed
//! producer keys. It neither owns an engine ticket nor holds a transaction.
mod saved;
mod stage;
mod worker;
use super::Temp;
use crate::journal::coverage::Timed;
use rustix::fs::{Mode, OFlags, open};
pub(crate) use saved::Saved;
use squeal_engine::assembly::{Haste, LocalCoverage, WorktreeEngine};
use squeal_json::{Value, object};
use squeal_keys::files::ObjectFormat;
use squeal_worktree::WorktreeEnv;
use stage::Stage;
use std::{
    collections::VecDeque,
    io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

fn bundle_file(path: &Path) -> io::Result<()> {
    if path.canonicalize()? != path
        || !std::fs::File::from(open(
            path,
            OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOFOLLOW,
            Mode::empty(),
        )?)
        .metadata()?
        .is_file()
    {
        return Err(io::Error::other("not a regular coverage bundle file"));
    }
    Ok(())
}

pub(super) fn provider(cli: &Path) -> Option<PathBuf> {
    let provider = cli
        .canonicalize()
        .ok()?
        .parent()?
        .parent()?
        .join("coverage/provider.mjs");
    bundle_file(&provider).ok()?;
    Some(provider)
}

/// The jobs that waiting runs may bring to one helper together, as in stable.
const MAX_JOBS: usize = 25;

struct Batch {
    stage: Stage,
    /// When its run was: its records keep this time, whichever helper maps them.
    at: i64,
    env: Arc<WorktreeEnv>,
    format: ObjectFormat,
    exclude: Value,
    jobs: Vec<Value>,
    keys: Vec<String>,
    wires: Vec<Value>,
    dropped: u64,
    /// The helper that it shared has failed.
    alone: bool,
    /// Of its run.
    haste: Haste,
}
impl Batch {
    /// `next` ran right after it, in the same place and by the same rules. So
    /// both leave out the same paths: a path is left out for its name only.
    fn joins(&self, next: &Self) -> bool {
        !self.alone
            && !next.alone
            && Arc::ptr_eq(&self.env, &next.env)
            && self.format == next.format
            && self.exclude == next.exclude
    }
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Stats {
    pub helpers: u64,
    pub pending: bool,
    pub commits: u64,
    pub drops: u64,
    /// How often the scores of all files were asked to be judged again.
    pub passes: u64,
    /// Commits with a record that waits for no other (`Haste::Now`), and the
    /// others with one that waits only a little (`Haste::Soon`).
    pub hurried: u64,
    pub soon: u64,
}

/// The batches come back only if the helper that they shared has failed.
type Mapped = (Vec<Batch>, io::Result<(Timed, u64)>);
struct Active {
    count: u64,
    haste: Haste,
    thread: thread::JoinHandle<Mapped>,
}

#[derive(Default)]
pub(crate) struct Mapper {
    pub(crate) pid: Arc<std::sync::atomic::AtomicU32>,
    queue: VecDeque<Batch>,
    stop: Arc<AtomicBool>,
    active: Option<Active>,
    /// The most of the records that were given out last.
    haste: Haste,
    pub stats: Stats,
}
impl Drop for Mapper {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(active) = self.active.take()
            && active.thread.join().is_err()
        {
            eprintln!("coverage mapper panicked at retirement");
        }
    }
}
impl Mapper {
    pub fn enqueue(&mut self, engine: &mut WorktreeEngine) {
        let Some(run) = engine.take_local_coverage() else {
            return;
        };
        match Batch::stage(engine, run) {
            Err(e) => {
                eprintln!("coverage staging: {e}");
                self.stats.drops += 1;
            }
            Ok(batch) => {
                self.stats.drops += batch.dropped;
                if batch.keys.is_empty() {
                    return;
                }
                self.queue.push_back(batch);
                self.stats.pending = true;
            }
        }
    }
    /// What it gave out last is saved, and it says so.
    pub fn committed(&mut self) {
        self.stats.commits += 1;
        match std::mem::take(&mut self.haste) {
            Haste::None => (),
            Haste::Soon => self.stats.soon += 1,
            Haste::Now => self.stats.hurried += 1,
        }
    }
    /// The batches of the next helper: the first, and those behind it that can join.
    fn next(&mut self) -> Vec<Batch> {
        let mut batches: Vec<_> = self.queue.pop_front().into_iter().collect();
        let mut jobs = batches.first().map_or(0, |b| b.jobs.len());
        while let Some(next) = self.queue.front() {
            jobs += next.jobs.len();
            if jobs > MAX_JOBS || !batches[0].joins(next) {
                break;
            }
            batches.extend(self.queue.pop_front());
        }
        batches
    }
    pub fn poll(&mut self, cli: &Path) -> Option<Timed> {
        if let Some(active) = &self.active {
            if !active.thread.is_finished() {
                return None;
            }
            let active = self.active.take().unwrap();
            let panicked = |_| (vec![], Err(io::Error::other("coverage mapper panicked")));
            let (batches, mapped) = active.thread.join().unwrap_or_else(panicked);
            match mapped {
                Ok((records, drops)) => {
                    self.stats.drops += drops;
                    self.haste = active.haste;
                    if !records.is_empty() {
                        return Some(records);
                    }
                }
                Err(e) => {
                    eprintln!("coverage mapper: {e}");
                    if batches.is_empty() {
                        self.stats.drops += active.count;
                    }
                    // One of them can be at fault. The others still get theirs.
                    for mut batch in batches.into_iter().rev() {
                        batch.alone = true;
                        self.queue.push_front(batch);
                    }
                }
            }
        }
        let mut batches = self.next();
        if !batches.is_empty() {
            let count = batches.iter().map(|b| b.keys.len() as u64).sum();
            let haste = batches.iter().map(|b| b.haste).max().unwrap_or_default();
            let pid = self.pid.clone();
            let stop = self.stop.clone();
            let bundle = cli.to_owned();
            match thread::Builder::new()
                .name("coverage-map".into())
                .spawn(move || {
                    let mapped = Batch::map(&batches, &stop, &bundle, &pid);
                    if mapped.is_ok() || batches.len() == 1 {
                        batches.clear();
                    }
                    (batches, mapped)
                }) {
                Ok(thread) => {
                    self.active = Some(Active {
                        thread,
                        count,
                        haste,
                    });
                    self.stats.helpers += 1;
                }
                Err(e) => {
                    self.stats.drops += count;
                    eprintln!("coverage thread: {e}");
                }
            }
        }
        self.stats.pending = self.active.is_some() || !self.queue.is_empty();
        None
    }
}
