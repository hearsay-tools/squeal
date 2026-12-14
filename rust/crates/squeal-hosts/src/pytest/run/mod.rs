//! Normalized, store-independent results for one project's tier (007 D6).
mod errors;
mod events;
mod observed;
mod report;
pub use events::parse_events;
pub use observed::Observed;
pub use report::{BatchReport, CheckResult, FileReport, Focused, Outcome, read_batch};
mod bytecode;
mod command;
mod finish;
mod slots;
use super::{
    batches::{BatchFile, split},
    environment::Environment,
    real,
    runtime::Scratch,
};
use crate::{
    identity::NativeIdentity,
    process::{
        group::{ProcessExit, start_group},
        pool::{ProcessPoolOptions, run_process_pool},
    },
};
use std::{
    collections::{BTreeMap, HashSet},
    io,
    path::{Component, Path, PathBuf},
    time::Instant,
};

pub struct RunOptions<'a> {
    pub batch_size: usize,
    pub alone: HashSet<String>,
    pub pool: ProcessPoolOptions<'a, Batch>,
    pub checks: BTreeMap<String, Vec<String>>,
    pub child_env: BTreeMap<String, String>,
    pub nice: u8,
    pub idle_io: bool,
}
impl Default for RunOptions<'_> {
    fn default() -> Self {
        Self {
            batch_size: 5,
            alone: Default::default(),
            pool: Default::default(),
            checks: Default::default(),
            child_env: Default::default(),
            nice: 10,
            idle_io: false,
        }
    }
}

/// The unit passed to pool callbacks. Scratch paths are valid only during the run.
pub struct Batch {
    pub index: usize,
    pub files: Vec<BatchFile>,
    pub base: PathBuf,
    pub events: PathBuf,
}
#[derive(Debug)]
pub struct BatchExit {
    pub index: usize,
    pub files: Vec<String>,
    pub exit: ProcessExit,
    pub signalled: bool,
    pub session_finished: bool,
}
#[derive(Debug, PartialEq, Eq, Default)]
pub enum RunEnd {
    #[default]
    Completed,
    Crashed,
    TimedOut,
}
#[derive(Debug)]
pub struct RunReport {
    pub project: String,
    pub identity: NativeIdentity,
    pub end: RunEnd,
    pub duration_ms: u64,
    pub cancelled: bool,
    /// Re-admit and re-key before retrying. No verdict is reusable.
    pub moved: bool,
    pub completed: Vec<FileReport>,
    pub batches: Vec<BatchExit>,
    pub session: Vec<String>,
    pub failure: Option<String>,
    pub notes: Vec<String>,
}

/// The caller owns scheduling and any persistence. An I/O error publishes nothing.
pub fn run_pytest(
    env: &Environment<'_>,
    files: &[String],
    opts: &RunOptions<'_>,
) -> io::Result<RunReport> {
    let start = Instant::now();
    let tree = env.tree;
    let mut report = RunReport::new(&env.project.name);
    if !env.is_current()? {
        return Ok(report.changed());
    }
    let overrides = match command::options(env, opts) {
        Ok(args) => args,
        Err(note) => return Ok(report.refused(note)),
    };
    for file in files {
        if file.is_empty()
            || Path::new(file)
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err(io::Error::other(format!("invalid pytest file id {file:?}")));
        }
    }
    let scratch = Scratch::new(tree)?;
    let dir = &scratch.0;
    let runtime = scratch.materialize()?;
    bytecode::prepare(env, dir)?;
    let command = command::Command {
        env,
        opts,
        overrides,
        dir,
        runtime: &runtime,
    };
    let batches = split(tree.root(), &env.cwd, files, opts.batch_size, |s| {
        opts.alone.contains(s)
    })
    .into_iter()
    .enumerate()
    .map(|(index, files)| Batch {
        index,
        files,
        base: dir.join(format!("base-{index}")),
        events: dir.join(format!("events-{index}.jsonl")),
    })
    .collect::<Vec<_>>();
    let keep_going = || scratch.check().is_ok() && opts.pool.should_continue.is_none_or(|f| f());
    let defaults = slots::ProjectSlots(real(tree.root()), env.project.name.clone());
    let options = ProcessPoolOptions {
        slots: Some(opts.pool.slots.unwrap_or(&defaults)),
        should_continue: Some(&keep_going),
        ..opts.pool
    };
    let pool = run_process_pool(&batches, &options, |batch, slot| {
        start_group(&command.group(batch, slot.expect("pytest pool has slots")))
    });
    if !env.is_current()? {
        return Ok(report.changed());
    }
    scratch.check()?;
    let root = real(tree.root());
    let rootdir = real(env.config.as_ref().map_or(&env.cwd, |c| c.rootdir()));
    let mut unfinished = vec![];
    for (i, batch) in batches.iter().enumerate() {
        let ids = batch
            .files
            .iter()
            .map(|f| f.path.clone())
            .collect::<Vec<_>>();
        let Some(unit) = pool.units.get(i) else {
            unfinished.push(format!("{} (not started)", ids.join(", ")));
            continue;
        };
        let input = finish::read_log(&batch.events)?;
        let parsed = read_batch(
            &root,
            &rootdir,
            tree.temp(),
            &batch.base,
            &ids,
            &opts.checks,
            &input,
        );
        let stderr = dir.join(format!("stderr-{i}.log"));
        if let Some(reason) = report.merge(parsed, unit, ids, &stderr, &opts.checks)? {
            unfinished.push(reason);
        }
    }
    scratch.check()?;
    report.finish(
        pool.cancelled,
        pool.expired,
        opts.pool.timeout_ms,
        files.len(),
        unfinished,
    );
    report.duration_ms = (start.elapsed().as_secs_f64() * 1000.).round() as u64;
    Ok(report)
}
