//! Translate an ordinary settled project policy, never a caller-built wire frame.
use super::*;
use squeal_policy::{Kind, LoadedPolicy, facts::PolicyFacts};
use squeal_scheduler::{Group, Moment, Policy};
use squeal_wire::{HostRunner, Launch};
use squeal_worktree::NodeLaunch;

pub(super) struct Config {
    pub loaded: LoadedPolicy,
    pub facts: PolicyFacts,
    pub timeout: Option<u64>,
    pub node: NodeLaunch,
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
    pub fn matches(&self, other: &Self) -> bool {
        self.loaded == other.loaded
            && self.hosts == other.hosts
            && self.node.program == other.node.program
            && self.node.env == other.node.env
    }
    pub fn read(reg: &Registration) -> io::Result<Self> {
        let env = &reg.env;
        let loaded = squeal_policy::load_policy(env.root());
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
        let timeout = facts.runner_timeout_ms().map(|n| n.ceil() as u64);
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
            loaded,
            facts,
            timeout,
            node,
            hosts,
            policy,
        })
    }

    pub fn start(&self, reg: &Registration, id: usize) -> io::Result<Session> {
        let (kind, options) = &self.hosts[id];
        let launch = Launch {
            program: self.node.program.clone(),
            cwd: reg.env.root().into(),
            temp: reg.env.temp().into(),
            env: self.node.env.clone().into_iter().collect(),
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
            let mut policy = Group::slow(moment, int(&slow["maxParallel"])?);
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
            policy.max_defer_ms = slow["maxDeferMs"].as_i64().map(|n| n as u64);
            scheduler.configure_group(slot(id)?, policy);
        }
        Ok(scheduler)
    }
}
