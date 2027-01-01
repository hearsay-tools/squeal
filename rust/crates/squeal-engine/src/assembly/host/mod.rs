//! The owner loop only polls. Native workers own their admission snapshots and
//! all process waits, including retirement before a replacement can start.
mod admission;
mod attempt;
pub(super) use admission::{Admission, Probe, Proving};
pub(super) use attempt::{Attempt, Polled};
mod container;
mod events;
pub use events::LocalCoverage;
pub(super) mod facts;
mod graph;
mod python;
mod report;
mod routed;
pub(super) use routed::{Routed, limits as width_limits};
pub(super) mod worker;
use super::*;
use crate::keying::{Identity, Producer};
use squeal_hosts::process::command::{GenericProcessHost, ProcessCommand};
use squeal_hosts::process::pool::ProcessPoolOptions;
use squeal_keys::environment::{EnvironmentDescriptor, RunnerEnvironment};
use squeal_wire::{
    ClientError, HostRunner,
    runner::{CancelDelivery, Closure, Environment, Pending, Shared},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
pub(super) use worker::{Reply, Worker};

/// One caller-authorized argv and the worktree file it checks. No shell,
/// no implicit file argument. Declare other inputs with policy.inputs.
#[derive(Clone, PartialEq)]
pub struct ProcessProject {
    pub project: String,
    pub file: String,
    pub argv: Vec<String>,
}
impl ProcessProject {
    pub(super) fn validate(&self) -> io::Result<()> {
        crate::paths::validate(self.file.as_bytes())?;
        if self.project.is_empty()
            || self.argv.first().is_none_or(String::is_empty)
            || self.argv.iter().any(|a| a.contains('\0'))
        {
            return Err(io::Error::other("invalid process project or argv"));
        }
        Ok(())
    }
}
#[derive(Clone, PartialEq)]
pub(super) enum Spec {
    Js(HostRunner, Value),
    Pytest(Value),
    Container(HostRunner, Value),
    Process(ProcessProject),
}
impl Spec {
    /// Node emits the same empty stream when a name filter hides all tests.
    /// Pytest checks deselections in its own report, per file.
    pub fn allows_empty(&self, env: &WorktreeEnv) -> bool {
        let project = match self {
            Self::Js(HostRunner::NodeTest, v) => &v["process"]["project"],
            Self::Container(HostRunner::NodeTest, v) => v,
            Self::Pytest(_) | Self::Container(HostRunner::Pytest, _) => return true,
            _ => return false,
        };
        let filter = |arg: &str| {
            matches!(
                arg.replace('_', "-").split('=').next(),
                Some("--test-name-pattern" | "--test-skip-pattern" | "--test-only")
            )
        };
        let options = project["env"]["NODE_OPTIONS"].as_str().or_else(|| {
            env.vars()
                .get(std::ffi::OsStr::new("NODE_OPTIONS"))?
                .to_str()
        });
        !project["argv"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .any(filter)
            && !options.is_some_and(|s| s.replace('"', "").split_whitespace().any(filter))
    }
    pub fn remote(&self) -> Option<String> {
        match self {
            Self::Container(_, v) => Some(format!("container {}", v["container"].as_str()?)),
            _ => None,
        }
    }
    fn kind(&self) -> Option<HostRunner> {
        match self {
            Self::Js(kind, _) | Self::Container(kind, _) => Some(*kind),
            Self::Pytest(_) => Some(HostRunner::Pytest),
            Self::Process(_) => None,
        }
    }
    /// How this runner's files share the worktree (TS `laneKey`, `backlogSlot`):
    /// its lane, and the files of one backlog slot if it cannot cancel a run.
    /// Each command has a lane of its own.
    pub fn lane(hosts: &[Self], part: usize) -> (usize, Option<usize>) {
        let own = &hosts[part];
        let first = |kind| hosts.iter().position(|h| h.kind() == Some(kind));
        let lane = own.kind().and_then(first).unwrap_or(part);
        let slot = match own.at().slot() {
            facts::Slot::None => None,
            facts::Slot::One => Some(1),
            facts::Slot::Batch => Some(match own {
                Self::Js(_, v) => batch_size(&v["process"]["project"]),
                Self::Pytest(v) | Self::Container(_, v) => batch_size(v),
                Self::Process(_) => 1,
            }),
        };
        (lane, slot)
    }
    pub fn required_project(&self) -> Option<&str> {
        match self {
            Self::Js(_, v) => v["process"]["project"]["name"].as_str(),
            Self::Pytest(v) | Self::Container(_, v) => v["name"].as_str(),
            Self::Process(p) => Some(&p.project),
        }
    }
}
/// The adapters' own default is 5 as well.
fn batch_size(project: &Value) -> usize {
    project["batchSize"].as_i64().unwrap_or(5) as usize
}
pub(super) enum Host {
    Js(Box<Session>),
    Routed(Box<Routed>),
    Pytest(Worker),
    Container(Worker),
    Process(Worker),
    /// No session: this runner failed, and `gaps` says why.
    Failed,
}

/// Why the walk of a test file does not name all that the file can read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Gap {
    /// Nothing else answers for those inputs, so the file keeps no result.
    Unverified(String),
    /// A computed import, or a source that does not parse. The run names what it
    /// imports, and its result is kept only under a key that holds those files
    /// and only if none of them moved since before the run (032-671, 032-740).
    /// Another worktree can import other files at the same key: no takeover.
    Learned(String),
}
pub(super) struct Discovery {
    pub producer: Producer,
    pub admission: Option<Arc<Admission>>,
    pub environment: Environment,
    pub closures: Vec<Closure>,
    pub incomplete: HashMap<TestFileRef, Gap>,
    /// For the user, once: something about this runner that costs time.
    pub remark: Option<String>,
}
impl Discovery {
    fn new(producer: Producer, runner: RunnerEnvironment, files: Vec<String>) -> Self {
        let closures = files
            .into_iter()
            .map(|path| Closure {
                test_file: TestFileRef::new(&runner.project, &path),
                paths: vec![path.into()],
                packages: None,
                imports: None,
                globs: None,
                own_walk: true,
            })
            .collect();
        Self {
            producer,
            admission: None,
            incomplete: HashMap::new(),
            remark: None,
            environment: Environment {
                runner,
                root: None,
                observed_loads: true,
                filters_from: None,
                optional_files: vec![],
                elsewhere: None,
                walks: None,
                packages: None,
                imports: None,
                roots: None,
            },
            closures,
        }
    }
}

impl Host {
    pub fn native(reg: &Registration, spec: Spec, policy: &Value, nice: u8) -> io::Result<Self> {
        let e = &reg.env;
        let tree = Arc::new(WorktreeEnv::new(
            e.root().into(),
            e.temp().into(),
            e.home().into(),
            e.git().into(),
            None,
            e.vars().clone(),
        )?);
        match spec {
            Spec::Container(kind, v) => container::start(reg, tree, kind, v, policy.clone(), nice),
            Spec::Pytest(v) => Ok(Self::Pytest(Worker::start(move |rx, stop| {
                python::serve(&tree, &v, nice, rx, &stop)
            })?)),
            Spec::Process(p) => Ok(Self::Process(Worker::start(move |rx, _| {
                worker::process(tree, p, nice, rx)
            })?)),
            Spec::Js(..) => unreachable!(),
        }
    }
    /// Whoever polls it is woken by its answers.
    pub fn on_answer(&self, ring: &squeal_wire::Ring) {
        match self {
            Self::Js(h) => h.on_answer(ring.clone()),
            Self::Pytest(w) | Self::Process(w) | Self::Container(w) => w.on_answer(ring.clone()),
            Self::Routed(h) => h.on_answer(ring.clone()),
            Self::Failed => (),
        }
    }
    /// Whether a stored result at a key with this environment may stand for a run
    /// on it. Not for a machine's Python or a command. The key of pytest and of a
    /// container names the install that the listing read (032-736). A JS key
    /// always has the install here. With the Node here too it says all of this
    /// environment, and a result at it needs no machine (032-1340). With the Node
    /// of a machine it needs one that has shown this install (032-663).
    pub fn takes_stored_results(&self, key: &EnvironmentDescriptor) -> bool {
        match self {
            Self::Js(_) | Self::Pytest(_) | Self::Container(_) => true,
            Self::Routed(r) => {
                let shown = || r.runner.lane().is_some_and(|lane| lane.install_matches());
                r.native.is_none() && (r.identity.is_of(key) || shown())
            }
            Self::Process(_) | Self::Failed => false,
        }
    }
    /// A failed slot has no session to lose; its gap keeps the listing incomplete.
    pub fn healthy(&self) -> bool {
        match self {
            Self::Failed => true,
            Self::Routed(h) => !h.worker.finished(),
            Self::Js(h) => h.lost().is_none(),
            Self::Pytest(w) | Self::Process(w) | Self::Container(w) => !w.finished(),
        }
    }
    /// Its publication holds without asking a native graph, once compared.
    pub fn comparable(&self) -> bool {
        (matches!(self, Self::Js(_)) || matches!(self, Self::Routed(r) if r.native.is_none()))
            && self.healthy()
            && self.omitted().is_some()
    }
    /// `HostValues::left_out`: None while the listing lacks files for no known reason.
    pub fn omitted(&self) -> Option<usize> {
        match self {
            Self::Routed(h) => h.omitted.load(Ordering::Acquire).try_into().ok(),
            Self::Js(h) => h.values().left_out(),
            _ => Some(0),
        }
    }
    pub fn pid(&self) -> i64 {
        match self {
            Self::Routed(h) => h.pid.load(Ordering::Acquire),
            Self::Js(h) => h.started().host.pid,
            _ => std::process::id().into(),
        }
    }
    pub fn run(
        &mut self,
        files: &[TestFileRef],
        options: Value,
        budget: Duration,
    ) -> Result<Run, ClientError> {
        match self {
            Self::Routed(h) => h.run(files, options, budget),
            Self::Js(h) => h.run(files, options, budget).map(Run::Js),
            Self::Pytest(w) | Self::Process(w) | Self::Container(w) => {
                w.run(files, options, budget)
            }
            Self::Failed => Err(ClientError::Closed),
        }
    }
}
/// A runner answered for a run that goes on in it (`src/runners/vitest/run.ts`).
pub(super) fn outlived(report: &Value) -> bool {
    (report.get("failure").and_then(Value::as_str))
        .is_some_and(|s| s.ends_with("; workers did not stop"))
}
pub(super) enum Run {
    Js(Pending<Value>),
    Native(Reply<Value>, Arc<AtomicBool>),
}
impl Run {
    pub fn id(&self) -> Option<i64> {
        match self {
            Self::Js(p) => Some(p.id()),
            _ => None,
        }
    }
    /// The runner kept a cut's deadline. Only what the run left behind still ends.
    pub fn answered(&self) -> bool {
        matches!(self, Self::Js(p) if p.answered())
    }
    pub fn try_take(&mut self) -> Option<Result<Value, ClientError>> {
        match self {
            Self::Js(p) => p.try_take(),
            Self::Native(p, _) => p.try_take(),
        }
    }
    pub fn cancel(
        &self,
        host: &mut Host,
        cause: CancelCause,
        budget: Duration,
    ) -> io::Result<Option<CancelDelivery>> {
        match (self, host) {
            (Self::Js(p), Host::Js(h)) => h
                .cancel_with(p.id(), cause, budget)
                .map(Some)
                .map_err(io::Error::other),
            (Self::Native(_, cancel), _) => {
                // Routed and native workers only carry a hard stop flag.
                if cause != CancelCause::Stop {
                    return Err(io::Error::new(
                        io::ErrorKind::Unsupported,
                        "runner has no signal channel",
                    ));
                }
                cancel.store(true, Ordering::Release);
                Ok(None)
            }
            _ => Err(io::Error::other("run no longer belongs to host")),
        }
    }
}
