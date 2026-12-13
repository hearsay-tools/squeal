//! Translate an ordinary settled project policy, never a caller-built wire frame.
use super::*;
use squeal_policy::ConfigFile;
use squeal_policy::{Kind, LoadedPolicy, facts::PolicyFacts};
use squeal_scheduler::{Group, Moment, Policy};
use squeal_wire::{HostRunner, Launch};
use std::io::Read;

pub(super) struct Config {
    pub loaded: std::sync::Arc<LoadedPolicy>,
    pub facts: PolicyFacts,
    pub timeout: Option<u64>,
    pub exits: (f64, f64),
    pub effective: WorktreeEnv,
    pub hosts: Vec<(HostRunner, Value)>,
    policy: Value,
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
        let env = &reg.env;
        let loaded = load(env.root())?;
        if !loaded.problems.is_empty() || loaded.unparsed {
            return Err(io::Error::other(format!(
                "squeal.config.json: {:?}",
                loaded.problems
            )));
        }
        let facts =
            PolicyFacts::of(env.root(), &loaded).map_err(|e| io::Error::other(e.to_string()))?;
        let p = &loaded.policy;
        let get = |key: &str| p.get(key).unwrap();
        if !get("pytest").as_array().unwrap().is_empty()
            || get("lint")["enabled"] == Value::Bool(true)
        {
            return Err(io::Error::other("pytest and lint are not JS test hosts"));
        }
        let timeout = get("runner")
            .get("timeoutMs")
            .filter(|v| !v.is_null())
            .map(int)
            .transpose()?
            .map(|n| n as u64);
        let temp = text(env.temp())?;
        let mut hosts = vec![];
        if facts.listing_runners().contains(&Kind::Vitest) {
            let mut options = object! {"childEnv"=>object!{}};
            if let Some(provider) = &reg.coverage_provider {
                options = object! {"childEnv"=>object!{},"coverage"=>object!{"provider"=>text(provider)?,"tempDir"=>temp}};
            }
            hosts.push((HostRunner::Vitest, options));
        }
        for (kind, key) in [
            (HostRunner::NodeTest, "nodeTest"),
            (HostRunner::Jest, "jest"),
        ] {
            for project in get(key).as_array().unwrap() {
                if project.get("container").is_some() {
                    return Err(io::Error::other("container execution not supported"));
                }
                let cache = env.temp().join(format!("cache-{}", hosts.len()));
                let options = object! {"childEnv"=>object!{},"process"=>object!{
                    "project"=>project.clone(),"tempDir"=>temp,"cacheDir"=>text(&cache)?,"coverage"=>true
                }};
                hosts.push((kind, options));
            }
        }
        let policy = object! {
            "observe"=>get("observe")["runtimeInputs"].clone(),
            "exclude"=>get("vitest")["exclude"].clone(),
            "excludeProjects"=>get("vitest")["excludeProjects"].clone(),
            "coverage"=>get("coverage")["enabled"].clone(),
            "coverageChildren"=>get("coverage")["children"].clone(),
            "tierSize"=>get("runner")["tierSize"].clone(),"inputs"=>get("inputs").clone()
        };
        let node = env
            .node_launch(&env.pinned_node())?
            .ok_or_else(|| io::Error::other("no worktree Node executable"))?;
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
                Some(node.program),
                node.env,
            )?,
            hosts,
            policy,
        })
    }

    pub fn start(&self, reg: &Registration, id: usize) -> io::Result<Session> {
        let (kind, options) = &self.hosts[id];
        let launch = Launch {
            program: self.effective.session_node().unwrap().into(),
            cwd: reg.env.root().into(),
            temp: reg.env.temp().into(),
            env: self.effective.vars().clone(),
            cli: reg.cli.clone(),
        };
        Session::start(
            launch,
            *kind,
            options.clone(),
            self.policy.clone(),
            reg.call_timeout,
        )
        .map_err(io::Error::other)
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
                return Err(io::Error::other("lint group requires native support"));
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
    use rustix::fs::{Mode, OFlags, open};
    const LIMIT: u64 = 1024 * 1024;
    let manifest = root.join("package.json");
    match manifest.symlink_metadata() {
        Ok(m) if !m.is_file() || m.len() > 16 * LIMIT => {
            return Err(io::Error::other("unsupported worktree package.json"));
        }
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => (),
    }
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let path = root.join(squeal_policy::POLICY_FILE);
    let file = match open(&path, flags, Mode::empty()) {
        Err(rustix::io::Errno::NOENT) => return Ok(LoadedPolicy::defaults()),
        Err(e) => return Err(io::Error::other(format!("{}: {e}", path.display()))),
        Ok(fd) => std::fs::File::from(fd),
    };
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("expected regular squeal.config.json"));
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() > LIMIT as usize {
        return Err(io::Error::other("squeal.config.json exceeds 1 MiB"));
    }
    let Value::Object(object) = squeal_json::parse(&String::from_utf8_lossy(&bytes))
        .map_err(|e| io::Error::other(format!("squeal.config.json: {e}")))?
    else {
        return Err(io::Error::other("expected object in squeal.config.json"));
    };
    Ok(LoadedPolicy::of(&ConfigFile::Object(object)))
}
