use super::*;
use crate::{endpoints::here, parts::host_cli};
use squeal_keys::{
    environment::{CoreEnvironment, KEY_FORMAT_VERSION, environment_record},
    packages::installed_dependencies,
};
use squeal_store::repos::TestFileRef;
use squeal_wire::{
    HostRunner, Launch,
    runner::{Environment, Session},
};
use std::{collections::HashSet, env, time::Duration};
const WAIT: Duration = Duration::from_secs(60);
fn node() -> Result<PathBuf, String> {
    if let Some(p) = env::var_os("SQUEAL_NODE") {
        return Ok(p.into());
    }
    env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .map(|d| d.join("node"))
        .find(|p| p.is_file())
        .ok_or("node not found".into())
}
fn start(
    root: &Path,
    temp: &Path,
    policy: &Value,
    entry: Option<&Value>,
) -> Result<Session, String> {
    let dist = dist();
    let launch = Launch {
        program: node()?,
        cli: host_cli(&dist),
        cwd: root.to_owned(),
        temp: temp.to_owned(),
        env: env::vars_os().collect(),
        // As the stable: only node:test files give way here.
        nice: entry.map_or(0, |_| squeal_hosts::process::DEFAULT_NICE),
        sweeps: false,
    };
    let coverage = policy["coverage"]["enabled"].as_bool() == Some(true)
        && policy["complexity"]["enabled"].as_bool() == Some(true);
    let p = object! {
        "observe" => policy["observe"]["runtimeInputs"].clone(),
        "exclude" => policy["vitest"]["exclude"].clone(),
        "excludeProjects" => policy["vitest"]["excludeProjects"].clone(),
        "coverage" => coverage,
        "coverageChildren" => policy["coverage"]["children"].clone(),
        "tierSize" => policy["runner"]["tierSize"].clone(),
        "inputs" => policy["inputs"].clone(),
    };
    let (kind, options) = if let Some(entry) = entry {
        (
            HostRunner::NodeTest,
            object! {"childEnv"=>object!{},"process"=>object!{"project"=>entry.clone(),"tempDir"=>temp.display().to_string(),"coverage"=>true}},
        )
    } else {
        (
            HostRunner::Vitest,
            object! {"childEnv"=>object!{},"coverage"=>object!{"provider"=>dist.join("coverage/provider.mjs").display().to_string(),"tempDir"=>temp.display().to_string()}},
        )
    };
    Session::start(launch, kind, options, p, WAIT).map_err(|e| e.to_string())
}
impl Job<'_> {
    pub fn run_host(&mut self, temp: &Path, entry: Option<&Value>) -> Result<(), String> {
        let mut session = start(self.root, temp, &self.policy, entry)?;
        let files = session
            .test_files(WAIT)
            .and_then(|p| p.wait())
            .map_err(|e| e.to_string())?;
        let envs = session
            .environment(WAIT)
            .and_then(|p| p.wait())
            .map_err(|e| e.to_string())?;
        for env in envs {
            self.project(&mut session, env, &files, entry)?;
        }
        session
            .close(Duration::from_secs(5))
            .map_err(|e| e.to_string())
    }
    fn project(
        &mut self,
        host: &mut Session,
        mut env: Environment,
        files: &[TestFileRef],
        entry: Option<&Value>,
    ) -> Result<(), String> {
        let name = env.runner.project.clone();
        let format = self.format;
        let identity = &host.started().host;
        let config = squeal_json::parse(&env.runner.resolved_config).unwrap_or(Value::Null);
        let listed: HashSet<_> = files
            .iter()
            .filter(|f| f.project == name)
            .map(|f| f.path.as_str())
            .collect();
        let mut runs = vec![];
        let mut patterns = None;
        let mut work = vec![];
        if let Some(entry) = entry {
            let owned = self.node_files(entry, &env, &config, &listed)?;
            if !owned.startup.is_empty() {
                env.runner.files.extend(owned.startup.iter().cloned());
                self.startup
                    .push(object! {"project"=>&name,"paths"=>owned.startup});
            }
            patterns = owned.patterns;
            work = owned.work;
        } else {
            for (i, n) in self.parts.iter().enumerate().filter(|(_, n)| !is_node(n)) {
                for r in items(&n.part["projects"])
                    .iter()
                    .filter(|r| r["descriptor"]["project"] == name.as_str())
                {
                    runs.push((&n.file, r));
                    if let Some(t) = r.get("testPatterns") {
                        patterns::record(&mut patterns, t);
                    }
                }
                for f in items(&n.part["testFiles"])
                    .iter()
                    .filter(|f| f["project"] == name.as_str())
                {
                    work.push((i, f.clone()));
                }
            }
        }
        let disk = install::Disk::new(self.root);
        let mut dependencies = installed_dependencies(&disk, env.root.as_deref().unwrap_or(""))
            .map_err(|e| e.to_string())?
            .dependency_keys(env.packages.as_ref());
        let variables = strings(&self.policy["env"]["allowlist"])
            .into_iter()
            .filter_map(|k| env::var(&k).ok().map(|v| (k, v)))
            .collect();
        let core = CoreEnvironment {
            node_version: identity.node_version.to_string(),
            platform: identity.platform.to_string(),
            arch: identity.arch.to_string(),
            installed_dependencies: dependencies.environment.clone(),
            env: variables,
        };
        if let Some(name) = entry.and_then(|e| e["container"].as_str())
            && let Some(target) = self.policy["containers"].get(name)
        {
            squeal_hosts::container::ContainerKey {
                descriptor: container::descriptor(self.root, target)?,
                core: core.clone(),
            }
            .apply(&mut env.runner);
        }
        let record = environment_record(
            &core,
            &env.runner,
            |p| here(self.root, p, format).ok().map(|v| v.0),
            saw_ci(),
            KEY_FORMAT_VERSION,
        )
        .map_err(|e| e.to_string())?;
        let desc = record.descriptor.to_json();
        let view = object! {"descriptor"=>desc.clone(),"snapshotOptions"=>snapshot_fields(&config)};
        for (file, run) in runs {
            if let Some(why) = check::difference(run, &view) {
                return Err(format!(
                    "refused: {file} ran project {} in another environment than this job's: {why} (the export as {file}'s, here as this job's)",
                    squeal_json::quote(&name)
                ));
            }
        }
        let mut e = Object::new();
        e.insert("project", &name);
        e.insert("hash", &record.hash);
        e.insert("descriptor", desc);
        if let Some(p) = patterns {
            e.insert("testPatterns", p);
        }
        self.envs.push(e.into());
        for (i, f) in work {
            if self.left_out(i, &f) {
                continue;
            }
            let path = text(&f["path"]);
            if !listed.contains(path) {
                self.count("unkeyed");
                continue;
            }
            let reference = TestFileRef::new(&name, path);
            let Ok(c) = host.closure(&reference, WAIT).and_then(|p| p.wait()) else {
                self.count("unkeyed");
                continue;
            };
            if c.packages
                .as_ref()
                .is_some_and(|p| p.builtins.iter().any(|b| b == "inspector"))
                && self.provider(i)
            {
                self.count("inspector");
                continue;
            }
            let deps = dependencies.of(c.packages.as_ref());
            self.key(i, &f, c, &env, &record.hash, deps)?;
        }
        Ok(())
    }
}
impl Job<'_> {
    pub(super) fn list_node(&mut self, temp: &Path, entry: &Value) -> Result<(), String> {
        let mut host = start(self.root, temp, &self.policy, Some(entry))?;
        let files = host
            .test_files(WAIT)
            .and_then(|p| p.wait())
            .map_err(|e| e.to_string())?;
        let envs = host
            .environment(WAIT)
            .and_then(|p| p.wait())
            .map_err(|e| e.to_string())?;
        for env in envs {
            self.owners.add(entry, &env, &files);
        }
        host.close(Duration::from_secs(5))
            .map_err(|e| e.to_string())
    }
}
