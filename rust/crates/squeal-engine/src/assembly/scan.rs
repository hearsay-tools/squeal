//! One outstanding discovery request. No waiting on a call behind a run.
use super::*;
use crate::keying::{Identity, Producer};
use squeal_wire::{
    ClientError,
    runner::{Closure, Environment, InvalidatedPath, Invalidation, Pending},
};
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct Scan {
    part: usize,
    call: Call,
    proof: Option<host::Reply<host::Discovery>>,
    files: VecDeque<TestFileRef>,
    pub parts: HashMap<String, u32>,
    pub environments: Vec<Environment>,
    pub admissions: HashMap<String, std::sync::Arc<host::Admission>>,
    pub producers: Vec<(String, Producer)>,
    pub closures: Vec<Closure>,
    pub incomplete: HashMap<TestFileRef, String>,
}
#[derive(Default)]
enum Call {
    #[default]
    Begin,
    Native(host::Reply<host::Discovery>),
    Routed(host::Reply<remote::Discovered>),
    Invalidate(Pending<Invalidation>),
    Recheck(Pending<Invalidation>),
    Affected(Pending<squeal_wire::runner::Affected>),
    List(Pending<Vec<TestFileRef>>),
    Environment(Pending<Vec<Environment>>),
    Closure(Pending<Closure>),
}
impl Scan {
    /// A valid scan must include exactly the returned environments plus the
    /// required project of each remaining host. One open-ended host (e.g.
    /// Vitest) makes absence unprovable until its environment arrives.
    pub fn projects<'a>(&'a self, config: &'a Config) -> Option<HashSet<&'a str>> {
        let pending = self.part + usize::from(matches!(self.call, Call::Closure(_)));
        let mut projects: HashSet<_> = config.hosts[pending..]
            .iter()
            .map(Spec::required_project)
            .collect::<Option<_>>()?;
        projects.extend(self.parts.keys().map(String::as_str));
        (!projects.is_empty()).then_some(projects)
    }

    /// A complete list, environment and every closure, including unchanged files.
    pub fn poll(
        &mut self,
        hosts: &mut [Host],
        changes: &[InvalidatedPath],
        edit: Option<&mut kit::KitEdit>,
        config: &Config,
        remote: &remote::Remote,
        budget: Duration,
    ) -> Result<bool, ClientError> {
        let Some(host) = hosts.get_mut(self.part) else {
            return Ok(true);
        };
        macro_rules! take {
            ($p:expr) => {
                match $p.try_take() {
                    Some(result) => result?,
                    None => return Ok(false),
                }
            };
        }
        if let Host::Routed(h) = host {
            match &self.call {
                Call::Begin => {
                    self.call =
                        Call::Routed(remote::Discovered::submit(h, changes, remote, budget)?)
                }
                Call::Routed(reply) => {
                    take!(reply).accept(self, config, self.part)?;
                    self.part += 1;
                    self.call = Call::Begin;
                }
                _ => unreachable!(),
            }
            return Ok(false);
        }
        let Host::Js(host) = host else {
            match &mut self.call {
                Call::Begin => {
                    let (Host::Pytest(worker) | Host::Process(worker) | Host::Container(worker)) =
                        host
                    else {
                        unreachable!()
                    };
                    self.call = Call::Native(worker.discover(budget)?);
                }
                Call::Native(call) => {
                    let reply = take!(call);
                    let name = &reply.environment.runner.project;
                    if Some(name.as_str()) != config.hosts[self.part].required_project()
                        || self.parts.insert(name.clone(), slot(self.part)?).is_some()
                    {
                        return Err(ClientError::Invalid(format!(
                            "wrong or duplicate project {name}"
                        )));
                    }
                    if let Some(admission) = reply.admission {
                        self.admissions.insert(name.clone(), admission);
                    } else if !matches!(config.hosts[self.part], Spec::Process(_)) {
                        return Err(ClientError::Invalid("missing producer admission".into()));
                    }
                    self.producers.push((name.clone(), reply.producer));
                    self.environments.push(reply.environment);
                    self.incomplete.extend(reply.incomplete);
                    self.closures.extend(reply.closures);
                    self.part += 1;
                    self.call = Call::Begin;
                }
                _ => unreachable!(),
            }
            return Ok(false);
        };
        self.call = match &mut self.call {
            Call::Native(_) | Call::Routed(_) => unreachable!(),
            Call::Begin if !changes.is_empty() => {
                Call::Invalidate(host.invalidate(changes, budget)?)
            }
            Call::Begin if edit.as_ref().is_some_and(|e| e.external()) => {
                match host.recheck(budget)? {
                    Some(p) => Call::Recheck(p),
                    None => Call::List(host.test_files(budget)?),
                }
            }
            Call::Begin => Call::List(host.test_files(budget)?),
            Call::Invalidate(p) => {
                // Always relist and refresh the full graph, including recreated projects.
                let reply = take!(p);
                if let Some(edit) = edit.filter(|e| !e.external()) {
                    edit.invalidated.entry(self.part).or_insert(reply);
                    Call::Affected(host.affected(std::slice::from_ref(&edit.path), budget)?)
                } else {
                    Call::List(host.test_files(budget)?)
                }
            }
            Call::Affected(p) => {
                let reply = take!(p);
                edit.unwrap().impact.entry(self.part).or_insert(reply);
                Call::List(host.test_files(budget)?)
            }
            Call::Recheck(p) => {
                let reply = take!(p);
                edit.unwrap().invalidated.entry(self.part).or_insert(reply);
                Call::List(host.test_files(budget)?)
            }
            Call::List(p) => {
                self.files = take!(p).into();
                Call::Environment(host.environment(budget)?)
            }
            Call::Environment(p) => {
                let part = slot(self.part)?;
                let envs = take!(p);
                let Spec::Js(kind, _) = &config.hosts[self.part] else {
                    unreachable!()
                };
                let expected = config.hosts[self.part].required_project();
                if envs.is_empty()
                    || envs.iter().any(|e| {
                        e.runner.runner_name != kind.as_str()
                            || expected.is_some_and(|p| e.runner.project != p)
                    })
                {
                    return Err(ClientError::Invalid(format!(
                        "missing or inconsistent {kind:?} environment"
                    )));
                }
                let producer = Producer {
                    identity: Identity::host(host.started())?,
                    env: config.effective.clone(),
                };
                for env in envs {
                    if env.runner.runner_version == "unavailable"
                        || self
                            .parts
                            .insert(env.runner.project.clone(), part)
                            .is_some()
                    {
                        return Err(ClientError::Invalid(format!(
                            "unavailable or duplicate project {}",
                            env.runner.project
                        )));
                    }
                    self.producers
                        .push((env.runner.project.clone(), producer.clone()));
                    self.environments.push(env);
                }
                if self
                    .files
                    .iter()
                    .any(|f| self.parts.get(&f.project) != Some(&part))
                {
                    return Err(ClientError::Invalid(
                        "incomplete environment for inventory".into(),
                    ));
                }
                self.next(host, budget)?
            }
            Call::Closure(p) => {
                self.closures.push(take!(p));
                self.next(host, budget)?
            }
        };
        Ok(false)
    }
    fn next(&mut self, host: &mut Session, budget: Duration) -> Result<Call, ClientError> {
        if let Some(file) = self.files.pop_front() {
            return Ok(Call::Closure(host.closure(&file, budget)?));
        }
        self.part += 1;
        Ok(Call::Begin)
    }
}

impl WorktreeEngine {
    /// Number of completed closure calls retained by this scan. Diagnostic
    /// only: resets on discard or release, not evidence of a complete inventory.
    pub fn discovered_closures(&self) -> usize {
        self.scan.closures.len()
    }
}

impl WorktreeEngine {
    /// A slow inventory write can outlive a venv, image or consent. Refresh
    /// just that producer before the final key comparison. Run this ahead of
    /// the disk fence, so a change during the probe cannot evade that fence.
    pub(super) fn producer_ready(&mut self) -> io::Result<bool> {
        let f = self.flight.as_ref().unwrap();
        if f.bar_all {
            return Ok(true);
        }
        let Some(Host::Pytest(worker) | Host::Container(worker)) = self.hosts.get(f.part) else {
            return Ok(true);
        };
        let Some(proof) = &self.scan.proof else {
            self.scan.proof = Some(
                worker
                    .discover(self.reg.call_timeout)
                    .map_err(io::Error::other)?,
            );
            return Ok(false);
        };
        let Some(reply) = proof.try_take() else {
            return Ok(false);
        };
        self.scan.proof = None;
        let reply = reply.map_err(io::Error::other)?;
        let project = &reply.environment.runner.project;
        if self.scan.parts.get(project) != Some(&slot(f.part)?) {
            return Err(io::Error::other(
                "producer changed project during completion",
            ));
        }
        // Unlike a local JS session each of these workers owns exactly one project.
        let index = self
            .scan
            .producers
            .iter()
            .position(|(name, _)| name == project)
            .unwrap();
        let admission = reply
            .admission
            .ok_or_else(|| io::Error::other("missing completion proof"))?;
        // Rechecking a newer selection must not attest the previous run or
        // replace the published proof at an otherwise identical key.
        if admission.local_selection() != self.inventory.selection(project)
            || admission.local_selection() != f.selection.as_ref()
        {
            self.invalidate_hosts();
            return Ok(false);
        }
        self.scan.admissions.insert(project.clone(), admission);
        self.scan.producers[index].1 = reply.producer;
        self.scan
            .closures
            .retain(|c| &c.test_file.project != project);
        self.scan.incomplete.retain(|f, _| &f.project != project);
        self.scan.incomplete.extend(reply.incomplete);
        self.scan.closures.extend(reply.closures);
        self.scan.environments[index] = reply.environment;
        Ok(true)
    }
}
