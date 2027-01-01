//! Translate an ordinary settled project policy, never a caller-built wire frame.
use super::*;
use squeal_hosts::process::runner_nice;
use squeal_policy::{Kind, LoadedPolicy, facts::PolicyFacts};
use squeal_remote::machine_share::ListingRetry;
use squeal_scheduler::{Group, Moment, Policy};
use squeal_wire::{HostRunner, Launch};
use std::sync::Arc;

pub(super) struct Config {
    pub loaded: Arc<LoadedPolicy>,
    pub facts: PolicyFacts,
    pub timeout: Option<u64>,
    pub exits: (f64, f64),
    pub effective: Arc<WorktreeEnv>,
    pub hosts: Vec<Spec>,
    pub policy: Value,
}

fn int(value: &Value) -> io::Result<usize> {
    value
        .as_i64()
        .and_then(|n| n.try_into().ok())
        .filter(|n| *n > 0)
        .ok_or_else(|| io::Error::other(format!("unsupported size {value:?}")))
}

impl Config {
    pub fn same_settings(&self, other: &Self) -> bool {
        self.loaded == other.loaded
            && self.hosts == other.hosts
            && self.effective.session_node() == other.effective.session_node()
            && self.effective.vars() == other.effective.vars()
    }
    pub fn read(reg: &Registration) -> io::Result<Self> {
        Self::read_after(reg, None)
    }
    pub fn reload(&self, reg: &Registration) -> io::Result<Self> {
        Self::read_after(reg, Some(&self.loaded))
    }
    fn read_after(reg: &Registration, last: Option<&LoadedPolicy>) -> io::Result<Self> {
        let env = &reg.env;
        let mut loaded = load(env.root())?;
        if let Some(last) = last {
            loaded.retain_previous(last);
        } else if loaded.needs_previous() {
            let problems: Vec<_> = loaded
                .problems
                .iter()
                .map(|p| p.to_string_lossy())
                .collect();
            let problems = problems.join("; ");
            return Err(io::Error::other(format!("squeal.config.json: {problems}")));
        }
        let facts =
            PolicyFacts::of(env.root(), &loaded).map_err(|e| io::Error::other(e.to_string()))?;
        let p = &loaded.policy;
        let get = |key: &str| p.get(key).unwrap();
        let timeout = get("runner")
            .get("timeoutMs")
            .filter(|v| !v.is_null())
            .map(int)
            .transpose()?
            .map(|n| n as u64);
        let temp = text(env.temp())?;
        let mut hosts = vec![];
        if facts.listing_runners().contains(&Kind::Vitest)
            && (reg.processes.is_empty() || squeal_policy::status::vitest_detected(env.root()))
        {
            let mut options = object! {"childEnv"=>object!{}};
            if get("coverage")["enabled"] == Value::Bool(true)
                && let Some(provider) = &reg.coverage_provider
            {
                options = object! {"childEnv"=>object!{},"coverage"=>object!{"provider"=>text(provider)?,"tempDir"=>temp}};
            }
            hosts.push(Spec::Js(HostRunner::Vitest, options));
        }
        for (kind, key) in [
            (HostRunner::NodeTest, "nodeTest"),
            (HostRunner::Jest, "jest"),
            (HostRunner::Pytest, "pytest"),
        ] {
            for project in get(key).as_array().unwrap() {
                // 020 D15.6: only the code gate prepares a built project.
                // Omit it before choosing a local, container or routed host.
                if kind == HostRunner::NodeTest && project.get("prepare").is_some() {
                    continue;
                }
                if project.get("container").is_some() {
                    hosts.push(Spec::Container(kind, project.clone()));
                    continue;
                }
                if host::facts::runner(host::facts::kind(kind)).native {
                    hosts.push(Spec::Pytest(project.clone()));
                    continue;
                }
                let cache = env.temp().join(format!("cache-{}", hosts.len()));
                let options = object! {"childEnv"=>object!{},"process"=>object!{
                    "project"=>project.clone(),"tempDir"=>temp,"cacheDir"=>text(&cache)?,"coverage"=>true
                }};
                hosts.push(Spec::Js(kind, options));
            }
        }
        for command in &reg.processes {
            command.validate()?;
            hosts.push(Spec::Process(command.clone()));
        }
        let policy = object! {
            "observe"=>get("observe")["runtimeInputs"].clone(),
            "exclude"=>get("vitest")["exclude"].clone(),
            "excludeProjects"=>get("vitest")["excludeProjects"].clone(),
            "coverage"=>get("coverage")["enabled"].clone(),
            "coverageChildren"=>get("coverage")["children"].clone(),
            "tierSize"=>get("runner")["tierSize"].clone(),"inputs"=>get("inputs").clone()
        };
        let needs_node = get("lint")["enabled"] == Value::Bool(true)
            || hosts.iter().any(|spec| matches!(spec, Spec::Js(..)));
        let (program, vars) = if needs_node {
            let node = env
                .node_launch(&env.pinned_node())?
                .ok_or_else(|| io::Error::other("no worktree Node executable"))?;
            (Some(node.program), node.env)
        } else {
            (None, env.vars().clone())
        };
        Ok(Self {
            exits: squeal_policy::worktree_exits(p),
            loaded: loaded.into(),
            facts,
            timeout,
            effective: WorktreeEnv::new(
                env.root().into(),
                env.temp().into(),
                env.home().into(),
                env.git().into(),
                program,
                vars,
            )?
            .into(),
            hosts,
            policy,
        })
    }

    pub fn start(
        &self,
        reg: &Registration,
        id: usize,
        remote: Option<&remote::Remote>,
    ) -> io::Result<Host> {
        self.start_with(reg, id, remote, None, None)
    }

    pub(super) fn start_with(
        &self,
        reg: &Registration,
        id: usize,
        remote: Option<&remote::Remote>,
        retry: Option<&Arc<ListingRetry>>,
        before: Option<Value>,
    ) -> io::Result<Host> {
        if let Spec::Pytest(project) = &self.hosts[id]
            && let Some(remote) =
                remote.filter(|r| r.python && r.handle.is_some() && r.identity.is_some())
        {
            let host = host::Routed::python(
                reg,
                project.clone(),
                self.policy.clone(),
                remote,
                runner_nice(&self.loaded),
                retry,
            )?;
            host.on_answer(&reg.ring);
            return Ok(host);
        }
        let Spec::Js(kind, options) = &self.hosts[id] else {
            let host = Host::native(
                reg,
                self.hosts[id].clone(),
                &self.policy,
                runner_nice(&self.loaded),
            )?;
            host.on_answer(&reg.ring);
            return Ok(host);
        };
        let launch = self.launch(reg);
        let mut options = options.clone();
        if let Some(before) = before
            && *kind == HostRunner::Vitest
            && let Value::Object(options) = &mut options
        {
            options.insert("before", before);
        }
        if let Some(remote) = remote.filter(|r| r.handle.is_some() && r.identity.is_some()) {
            let host = host::Routed::start(
                reg,
                launch,
                *kind,
                options,
                self.policy.clone(),
                remote,
                retry,
            )?;
            host.on_answer(&reg.ring);
            return Ok(host);
        }
        let session = Session::start(
            launch,
            *kind,
            options,
            self.policy.clone(),
            reg.call_timeout,
        )
        .map_err(io::Error::other)?;
        let host = Host::Js(Box::new(session));
        host.on_answer(&reg.ring);
        Ok(host)
    }

    fn launch(&self, reg: &Registration) -> Launch {
        Launch {
            program: self.effective.session_node().unwrap().into(),
            cwd: reg.env.root().into(),
            temp: reg.env.temp().into(),
            env: self.effective.vars().clone(),
            cli: reg.cli.clone(),
            nice: runner_nice(&self.loaded),
            sweeps: true,
        }
    }

    /// Start one failed runner beside the others, off the owner's loop.
    pub fn attempt(
        &self,
        reg: &Registration,
        id: usize,
        remote: &remote::Remote,
        asked: bool,
    ) -> io::Result<Option<host::Attempt>> {
        let spec = &self.hosts[id];
        if let Spec::Js(kind, options) = spec {
            if spec.at().own_node() {
                self.project_node(&options["process"]["project"], &mut vec![])?;
            }
            return host::Attempt::js(
                self.launch(reg),
                *kind,
                options.clone(),
                self.policy.clone(),
                reg.call_timeout,
            )
            .map(Some);
        }
        let retry = if !asked
            && remote.python
            && matches!(spec, Spec::Pytest(_))
            && let Some(machine) = &remote.handle
        {
            let Ok(permit) = remote::retry_permit(machine) else {
                return Ok(None);
            };
            permit
        } else {
            None
        };
        // A missing session and a failed listing both retry through the
        // same lane as first discovery. Its policy alone can choose local.
        match self.start_with(reg, id, Some(remote), retry.as_ref(), None)? {
            Host::Routed(host) => host::Attempt::routed(host, remote, reg.call_timeout, retry),
            host => host::Attempt::native(host, reg.call_timeout),
        }
        .map(Some)
    }

    pub fn limits(&self, id: usize) -> &Value {
        match self.facts.groups()[id].index {
            Some(n) => &self.loaded.policy.get("checks").unwrap()[n]["limits"],
            None => self.loaded.policy.get("slow").unwrap(),
        }
    }
    pub fn scheduler(&self) -> io::Result<Scheduler> {
        let runner = self.loaded.policy.get("runner").unwrap();
        let mut scheduler = Scheduler::new(Policy::new(
            int(&runner["tierSize"])?,
            int(&runner["backlogTierSize"])?,
            self.timeout,
        ));
        let slow = self.loaded.policy.get("slow").unwrap();
        let groups = self.facts.groups();
        for (id, g) in groups.iter().enumerate() {
            let moment = match g.at.as_str() {
                Some("edit") => Moment::Edit {
                    quiet_ms: g.quiet_ms.ceil() as u64,
                },
                Some("pause") => Moment::Pause,
                Some("stop") => Moment::Stop,
                Some("commit") => Moment::Commit,
                Some("manual") => Moment::Manual,
                _ => return Err(io::Error::other("unsupported group trigger")),
            };
            if g.select_kind() == "lint" {
                // Analysis owns this trigger. Keep the original slot numbers for tests.
                continue;
            }
            let limits = self.limits(id);
            let parallel = limits
                .get("maxParallel")
                .map(int)
                .transpose()?
                .unwrap_or(int(&runner["tierSize"])?);
            let mut policy = Group::slow(moment, parallel);
            policy.workers_per_file = limits.get("maxWorkers").map(int).transpose()?.unwrap_or(1);
            policy.after_fast = g.after.iter().any(|name| *name == "tests");
            for name in &g.after {
                if *name != "tests" {
                    let pos = groups
                        .iter()
                        .position(|g| g.name == *name)
                        .ok_or_else(|| io::Error::other("unknown group dependency"))?;
                    policy.after.push(slot(pos)?);
                }
            }
            let priority = limits.get("priority").and_then(Value::as_str);
            policy.cuts = g.index.is_some() && priority != Some("low");
            policy.low = !policy.cuts;
            policy.ungated = policy.cuts
                && moment == Moment::Edit { quiet_ms: 0 }
                && g.after.is_empty()
                && limits.get("maxWorkers").is_none_or(Value::is_null);
            let defer = if g.name == "slow" {
                Some(slow)
            } else {
                limits.get("deferUnderLoad")
            };
            policy.max_defer_ms = defer.map(|v| match v["maxDeferMs"] {
                Value::Real(ms) => ms.ceil() as u64,
                Value::Int(ms) => ms as u64,
                _ => 600_000,
            });
            scheduler.configure_group(slot(id)?, policy);
        }
        Ok(scheduler)
    }
}

// Registration uses the same config size limit as the Node pin resolver.
// A FIFO must not block an engine loop or be interpreted as default policy.
fn load(root: &Path) -> io::Result<LoadedPolicy> {
    let manifest = root.join("package.json");
    match manifest.symlink_metadata() {
        Ok(m) if !m.is_file() || m.len() > 16 << 20 => {
            return Err(io::Error::other("unsupported worktree package.json"));
        }
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => (),
    }
    squeal_policy::load_bounded_policy(root)
}

impl WorktreeEngine {
    /// Side passes share this registration's Git object identity, pinned launch
    /// environment and runner ownership. Never infer them from the daemon.
    pub fn analysis_environment(&self) -> (Arc<WorktreeEnv>, squeal_keys::files::ObjectFormat) {
        (self.config.effective.clone(), self.listing.format())
    }

    pub fn analysis_runner(&self, project: &str) -> Kind {
        self.config.facts.runner_kind(project)
    }
}
