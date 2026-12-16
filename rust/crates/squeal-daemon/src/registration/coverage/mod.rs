//! A registration owns at most one Node helper. It works only on committed
//! producer keys. It neither owns an engine ticket nor holds a transaction.
mod stage;
mod worker;
use super::Temp;
use crate::journal::coverage::Records;
use rustix::fs::{Mode, OFlags, open};
use squeal_engine::assembly::{LocalCoverage, WorktreeEngine};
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

struct Batch {
    stage: Stage,
    env: Arc<WorktreeEnv>,
    format: ObjectFormat,
    exclude: Value,
    jobs: Vec<Value>,
    keys: Vec<String>,
    wires: Vec<Value>,
    dropped: u64,
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Stats {
    pub helpers: u64,
    pub pending: bool,
    pub commits: u64,
    pub drops: u64,
}

struct Active {
    at: i64,
    count: u64,
    thread: thread::JoinHandle<io::Result<(Records, u64)>>,
}

#[derive(Default)]
pub(crate) struct Mapper {
    pub(crate) pid: Arc<std::sync::atomic::AtomicU32>,
    queue: VecDeque<(i64, Batch)>,
    stop: Arc<AtomicBool>,
    active: Option<Active>,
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
        let at = engine.pending_run().unwrap().batch.at;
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
                if self.queue.len() >= 4 {
                    self.stats.drops += batch.keys.len() as u64;
                    return;
                }
                self.queue.push_back((at, batch));
                self.stats.pending = true;
            }
        }
    }
    pub fn poll(&mut self, cli: &Path) -> Option<(i64, Records)> {
        if let Some(active) = &self.active {
            if !active.thread.is_finished() {
                return None;
            }
            let active = self.active.take().unwrap();
            match active
                .thread
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("coverage mapper panicked")))
            {
                Ok((records, drops)) => {
                    self.stats.drops += drops;
                    if !records.is_empty() {
                        return Some((active.at, records));
                    }
                }
                Err(e) => {
                    self.stats.drops += active.count;
                    eprintln!("coverage mapper: {e}");
                }
            }
        }
        if let Some((at, batch)) = self.queue.pop_front() {
            let count = batch.keys.len() as u64;
            let pid = self.pid.clone();
            let stop = self.stop.clone();
            let bundle = cli.to_owned();
            match thread::Builder::new()
                .name("coverage-map".into())
                .spawn(move || batch.map(&stop, &bundle, &pid))
            {
                Ok(thread) => {
                    self.active = Some(Active { thread, count, at });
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
