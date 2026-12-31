//! One assembly owns the shared machine. The registration supplies short store callbacks.
mod coverage;
mod discover;
mod dormant;
#[cfg(test)]
pub(super) use discover::Discovered;
pub(super) use discover::{Discovery, Listed};
mod proof;
mod wake;
type ListingFailure = (String, Option<Value>);
use super::*;
pub(super) use proof::{Inputs, provenance};
use squeal_remote::{
    daemon_lane::{DaemonOptions, DaemonRemote, create_daemon_remote_deferred},
    machine_share::ListingRetry,
    pool_router::WalkCut,
    pools::RemotePool,
    registry::verified_reader,
    remote_key::MachineCore,
    settings::{self, RemoteTier},
};
use squeal_scheduler::{RemoteUnbound, capacity::Handoff};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

#[derive(Default)]
pub(super) struct Remote {
    pub handle: Option<Arc<DaemonRemote>>,
    pub environment: Option<Arc<WorktreeEnv>>,
    pub lookup: dormant::Dormant,
    pub inputs: Arc<Mutex<Inputs>>,
    pub handoff: Option<Handoff>,
    resume: Arc<AtomicBool>,
    /// What a run there can still tell, with the key of the last run.
    pub retry: HashMap<TestFileRef, String>,
    pub retry_discovery: bool,
    pub owed: Vec<(Vec<TestFileRef>, u64)>,
    pub listing: Option<ListingFailure>,
    checked: Option<u64>,
    initial: bool,
    wake_hint: bool,
    pub python: bool,
    pub machine: MachineCore,
    pub identity: Option<crate::keying::Identity>,
    pub prepared: HashMap<usize, Host>,
    /// What each machine was when any worktree of this clone connected last.
    records: Option<Box<dyn Fn() -> Vec<Option<MachineCore>> + Send>>,
}
impl Remote {
    /// Each project that a machine listed was listed on a machine as all of
    /// them are now, as far as known. What is not known does not stand.
    pub fn machines_stand(&self, index: &crate::keying::Index) -> bool {
        let there = |p: &&crate::keying::ProjectKey| p.elsewhere.is_some();
        let mut listed = index.projects.values().filter(there).peekable();
        if listed.peek().is_none() {
            return true;
        }
        let known = self.records.as_ref().map(|read| read()).unwrap_or_default();
        let same = |p: &crate::keying::ProjectKey| {
            let d = &p.environment.descriptor;
            let listed = (&d.node_version, &d.platform, &d.arch);
            let is = |m: &MachineCore| (&m.node_version, &m.platform, &m.arch) == listed;
            known.iter().all(|m| m.as_ref().is_some_and(is))
        };
        !known.is_empty() && listed.all(same)
    }
}

fn start_background(remote: &DaemonRemote) {
    match remote {
        DaemonRemote::Stack(r) => r.start_walk(),
        DaemonRemote::Legacy(p) => p.wake(),
    }
}
impl Drop for Remote {
    fn drop(&mut self) {
        if let Some(r) = self.handle.take() {
            r.begin_exit();
            if let Err(e) = r.release() {
                eprintln!("remote release: {e}")
            }
        }
    }
}
impl WorktreeEngine {
    /// Call once after restoring the writer snapshot, before the first step.
    pub fn configure_remote(
        &mut self,
        configure: impl FnOnce(&mut DaemonOptions),
    ) -> io::Result<()> {
        let env = self.config.effective.clone();
        let common = squeal_store::layout::resolve_common_dir(env.root())?
            .ok_or_else(|| io::Error::other("no git common directory"))?;
        let settings = settings::load_remote_settings(&env);
        let mut machine = MachineCore::default();
        let root = common
            .parent()
            .filter(|_| common.ends_with(".git"))
            .unwrap_or(env.root());
        let stack = settings.stack_for(root, &common);
        self.remote.python = stack.as_ref().is_some_and(|(_, s)| {
            s.pools.iter().any(|p| {
                p.lane()
                    .is_some_and(|l| l.runners.contains(&settings::RemoteRunner::Pytest))
            })
        });
        if stack.is_some()
            && self.config.loaded.policy.get("remote").unwrap()["allowed"] == Value::Bool(true)
            && self.config.hosts.iter().any(|s| {
                matches!(s, Spec::Js(..)) || self.remote.python && matches!(s, Spec::Pytest(_))
            })
        {
            // Protocol 1 always builds an adapter during start. Use an inert
            // node:test handshake in our private temp directory, never a project.
            let project = object! {
                "name"=>"identity", "include"=>squeal_json::array![],
                "env"=>object!{}, "argv"=>squeal_json::array![],
            };
            let launch = squeal_wire::Launch {
                program: env
                    .session_node()
                    .or(self.reg.env.session_node())
                    .ok_or_else(|| io::Error::other("no registered remote transport Node"))?
                    .into(),
                cli: self.reg.cli.clone(),
                env: env.vars().clone(),
                cwd: env.temp().into(),
                temp: env.temp().into(),
                nice: squeal_hosts::process::runner_nice(&self.config.loaded),
                sweeps: false,
            };
            let probe = squeal_wire::Client::start(
                launch,
                squeal_wire::HostRunner::NodeTest,
                object! {"childEnv"=>object!{},"process"=>object!{"project"=>project}},
                object! {},
                self.reg.call_timeout,
            )
            .map_err(io::Error::other)?;
            machine = MachineCore::try_from(&probe.started().host).map_err(io::Error::other)?;
            self.remote.identity = Some(crate::keying::Identity::host(probe.started())?);
            // With a machine, perhaps no other Node ever starts here.
            self.program = executable::running(probe.started().host.pid);
            probe
                .close(self.reg.close_timeout)
                .map_err(io::Error::other)?;
        }
        self.remote.machine = machine.clone();
        let mut options = DaemonOptions::new(env, common, machine, Some(self.reg.cli.clone()));
        options.nice = squeal_hosts::process::runner_nice(&self.config.loaded);
        configure(&mut options);
        if let Some((key, stack)) = &stack {
            self.remote.lookup.configure(&options, key, stack);
            let (get, key, stack) = (options.get_meta.clone(), key.clone(), stack.clone());
            self.remote.records = Some(Box::new(move || {
                let read = verified_reader(|k| get(k));
                let of = |pool: &RemotePool| match pool {
                    RemotePool::Remote(lane) => Some(read(&key, lane)),
                    RemotePool::Local { .. } => None,
                };
                stack.pools.iter().filter_map(of).collect()
            }));
        }
        let bound = options.on_bound.clone();
        let flag = self.remote.resume.clone();
        options.on_bound = Arc::new(move || {
            flag.store(true, Ordering::Release);
            bound()
        });
        let healed = options.hooks.recovered.clone();
        let flag = self.remote.resume.clone();
        options.hooks.recovered = Arc::new(move || {
            flag.store(true, Ordering::Release);
            healed()
        });
        self.remote.environment = Some(self.config.effective.clone());
        Inputs::attach(
            &self.remote.inputs,
            &mut options.hooks,
            self.config.effective.clone(),
        );
        self.remote.stage_coverage(&mut options);
        self.remote.initial = true;
        let (handle, eager) = create_daemon_remote_deferred(options).map_err(io::Error::other)?;
        self.remote.handle = handle.map(Arc::new);
        if eager {
            self.note_began();
        }
        if let Some(handle) = &self.remote.handle {
            for (id, spec) in self.config.hosts.iter().enumerate() {
                if (matches!(spec, Spec::Js(..))
                    || self.remote.python && matches!(spec, Spec::Pytest(_)))
                    && self.remote.identity.is_some()
                {
                    let host = self.config.start(&self.reg, id, Some(&self.remote))?;
                    self.remote.prepared.insert(id, host);
                }
            }
            if eager {
                handle.start_walk();
            }
        }
        Ok(())
    }
    pub fn remote(&self) -> Option<&Arc<DaemonRemote>> {
        self.remote.handle.as_ref()
    }
    pub fn remote_capacity(&mut self, handoff: Handoff) {
        self.remote.handoff = Some(handoff);
    }
    pub fn listing_failure(&self) -> Option<(String, Option<Value>)> {
        self.remote.listing.clone()
    }
    pub fn retry_outages(&mut self, files: impl IntoIterator<Item = TestFileRef>) {
        let unkeyed = files.into_iter().map(|f| (f, String::new()));
        self.remote.retry.extend(unkeyed);
    }
    /// The last run of this file at this key told us nothing to save, for want
    /// of the machine. Another run here would say the same (032-1278).
    pub fn awaits_machine(&self, file: &TestFileRef, key: &str) -> bool {
        self.remote().is_some() && self.remote.retry.get(file).is_some_and(|at| at == key)
    }
    /// An explicit wake only starts the walk (032-431). What it finds, also why
    /// no pool is free, is `settled_cut`'s, for a caller that may wait and that
    /// can be told more than "refused" (032-1091).
    pub fn admit_remote_wake(&self) {
        if let Some(remote) = self.remote() {
            if remote.dormant() {
                self.remote.lookup.abort();
                start_background(remote);
            }
            remote.reach_now();
        }
    }
    /// The owner never waits for a `whenFull: "wait"` walk: it starts the walk
    /// and reads one cut. Other stacks and legacy pools settle first.
    pub fn wake_remote(&self, owed: bool) -> Result<(), RemoteUnbound> {
        let Some(remote) = self.remote() else {
            return Ok(());
        };
        let waits = remote.waits_for_lease();
        if remote.dormant() {
            self.remote.lookup.abort();
            if waits {
                remote.start_walk();
            } else {
                remote.wake();
            }
        }
        let why = match remote.cut().filter(|_| waits) {
            Some(WalkCut::Walking(line) | WalkCut::Unbound(line)) => Some(line),
            Some(WalkCut::Bound | WalkCut::Ended) => None,
            None => remote.why(),
        };
        if let Some(why) = why {
            return Err(RemoteUnbound::new(&why, waits, owed));
        }
        remote.reach_now();
        Ok(())
    }
    // Wake hints last until the gate, not until the planner consumes the
    // edit. A quiet reconciliation must not wake for an earlier revision.
    pub(super) fn note_remote_edit(&mut self, rev: &Staged) {
        if !self.remote.initial
            && !self.remote.wake_hint
            && self.remote().is_some_and(|r| r.dormant())
        {
            let code = wake::relevant(&self.config);
            self.remote.wake_hint = rev
                .changes()
                .iter()
                .any(|c| self.ledger.paths().resolve(c.path).is_some_and(&code));
        }
    }
    pub(super) fn remote_gate(&mut self) -> io::Result<bool> {
        let Some(remote) = self.remote.handle.as_ref() else {
            return Ok(false);
        };
        if remote.dormant() && self.remote.checked != Some(self.ledger.epoch()) {
            let wake = if std::mem::take(&mut self.remote.initial) {
                self.ledger.head().is_some_and(|h| h.dirty)
                    && self
                        .listing
                        .dirty_matches(wake::relevant(&self.config))
                        .unwrap_or(true)
                    || (!self.can_list_dormant() && self.unlisted_debt())
            } else {
                std::mem::take(&mut self.remote.wake_hint)
                    || (self.tentative_inventory() && !self.affected.is_empty())
            };
            self.remote.checked = Some(self.ledger.epoch());
            if wake {
                start_background(remote);
            }
        }
        let dormant = remote.dormant();
        self.scheduler.remote_dormant(dormant);
        Ok(dormant)
    }
    pub(super) fn resume_remote(&mut self) -> io::Result<()> {
        if !self.remote.resume.load(Ordering::Acquire) && self.remote.owed.is_empty() {
            return Ok(());
        }
        // Not with an ended run, whose files `remember` has not seen. With
        // slots there may be no moment without any run.
        let c = self.control();
        if !c.ready || c.settling {
            return Ok(());
        }
        if self.remote.resume.swap(false, Ordering::AcqRel) {
            let retries = std::mem::take(&mut self.remote.retry);
            for f in retries.into_keys() {
                if let Some(id) = self.inventory.id(&self.ledger, &f)
                    && self
                        .scheduler
                        .state(id)
                        .is_none_or(|(_, p)| p == Phase::Unknown)
                {
                    self.request(&[f], self.now)?;
                }
            }
        }
        for (files, until) in std::mem::take(&mut self.remote.owed) {
            if let Err(e) = self.request(&files, until) {
                self.last_loss = Some(e.to_string());
            }
        }
        Ok(())
    }
    pub(super) fn refresh_routes(&mut self) {
        if self.remote.handle.is_none() {
            return;
        }
        // The settings as they are for this step, read once for each part and
        // only if a queued file asks.
        let mut policies = HashMap::<_, std::cell::OnceCell<_>>::new();
        self.scheduler.refresh_routes(|w| {
            let Some(Host::Routed(h)) = self.hosts.get(w.part as usize) else {
                return (Placement::Local, Placement::Local);
            };
            let f = self.inventory.file(&self.ledger, w.id).json();
            let policy = policies.entry(w.part).or_default();
            let place = |tier| {
                if h.runner.runs_remotely(tier, &f, policy) {
                    // A fresh pass has no admission yet. The last fast run's
                    // grant is not a ceiling on this host's slow workers.
                    let width = if h.pass_owned(tier) {
                        None
                    } else {
                        h.runner.remote_grant()
                    };
                    Placement::Remote(width)
                } else {
                    Placement::Local
                }
            };
            let group = &self.config.facts.groups()[self.inventory.owner(w.id)];
            let tier = if w.group.is_none() {
                RemoteTier::Background
            } else if group.name == "slow" {
                RemoteTier::Slow
            } else {
                RemoteTier::Group
            };
            (place(tier), place(RemoteTier::Edit))
        });
    }
}
pub fn heals(reason: &Value) -> bool {
    remote_reason(reason, false)
}

/// Even an unrepeatable post-run refusal leaves a remote file unknown.
pub(crate) fn remote_reason(reason: &Value, include_completed: bool) -> bool {
    match reason["kind"].as_str() {
        Some("several") => reason["reasons"]
            .as_array()
            .is_some_and(|rs| rs.iter().any(|r| remote_reason(r, include_completed))),
        Some("remote-refused") if reason["proofRefused"].as_bool() == Some(true) => {
            include_completed
        }
        Some(kind) => squeal_scheduler::heals_on_recovery(kind, reason["state"].as_str()),
        None => false,
    }
}
/// A sleeping machine denies an automatic retry, unless a connection is owed
/// and a wake is left for it. That retry has no permit, for it wakes.
pub(super) fn retry_permit(remote: &DaemonRemote) -> Result<Option<Arc<ListingRetry>>, ()> {
    match remote.listing_retry() {
        None if remote.may_wake() => Ok(None),
        permit => permit.ok_or(()).map(Some),
    }
}
impl Remote {
    /// Only a timed retry needs permission. A sleeping machine denies it;
    /// the owner still services the watcher so a real edit can wake it.
    pub(super) fn discovery_permit(
        &self,
        timed_gap: bool,
    ) -> Result<Option<Arc<ListingRetry>>, ()> {
        self.handle
            .as_ref()
            .filter(|_| self.retry_discovery || timed_gap)
            .map_or(Ok(None), |r| retry_permit(r))
    }
    /// `keys`: those that the files of the batch were sent with.
    pub(super) fn remember(
        &mut self,
        report: Option<&Value>,
        batch: &ResultBatch,
        keys: Vec<String>,
    ) {
        let recover = report.and_then(|r| r.get("notRun")).is_some_and(heals);
        for (file, key) in batch.files.iter().zip(keys) {
            // What a machine has to say, and a run here could not (032-1263).
            // Any other `Seen` is of a file that keeps no result from there either.
            let not_kept = file.there_only && file.decision == crate::outcomes::Decision::Seen;
            if not_kept || recover && file.decision != crate::outcomes::Decision::Accepted {
                self.retry.insert(file.file.clone(), key);
            } else {
                self.retry.remove(&file.file);
            }
        }
    }
}
