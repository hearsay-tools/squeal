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
    files: VecDeque<TestFileRef>,
    pub parts: HashMap<String, u32>,
    pub environments: Vec<Environment>,
    pub producers: Vec<(String, Producer)>,
    pub closures: Vec<Closure>,
}
#[derive(Default)]
enum Call {
    #[default]
    Begin,
    Invalidate(Pending<Invalidation>),
    List(Pending<Vec<TestFileRef>>),
    Environment(Pending<Vec<Environment>>),
    Closure(Pending<Closure>),
}
fn required_project(options: &Value) -> Option<&str> {
    options["process"]["project"]["name"].as_str()
}

impl Scan {
    /// A valid scan must include exactly the returned environments plus the
    /// required project of each remaining host. One open-ended host (e.g.
    /// Vitest) makes absence unprovable until its environment arrives.
    pub fn projects<'a>(&'a self, config: &'a Config) -> Option<HashSet<&'a str>> {
        let pending = self.part + usize::from(matches!(self.call, Call::Closure(_)));
        let mut projects: HashSet<_> = config.hosts[pending..]
            .iter()
            .map(|(_, options)| required_project(options))
            .collect::<Option<_>>()?;
        projects.extend(self.parts.keys().map(String::as_str));
        (!projects.is_empty()).then_some(projects)
    }

    /// A complete list, environment and every closure, including unchanged files.
    pub fn poll(
        &mut self,
        hosts: &mut [Session],
        changes: &[InvalidatedPath],
        config: &Config,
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
        self.call = match &mut self.call {
            Call::Begin if !changes.is_empty() => {
                Call::Invalidate(host.invalidate(changes, budget)?)
            }
            Call::Begin => Call::List(host.test_files(budget)?),
            Call::Invalidate(p) => {
                // Always relist and refresh the full graph, including recreated projects.
                take!(p);
                Call::List(host.test_files(budget)?)
            }
            Call::List(p) => {
                self.files = take!(p).into();
                Call::Environment(host.environment(budget)?)
            }
            Call::Environment(p) => {
                let part = slot(self.part)?;
                let envs = take!(p);
                let (kind, options) = &config.hosts[self.part];
                let expected = required_project(options);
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
