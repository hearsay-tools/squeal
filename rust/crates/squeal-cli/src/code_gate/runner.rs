//! One isolated protocol-1 session per adapter. Only completed files give evidence.
mod prepare;
pub use super::evidence::Evidence;
use super::{Stop, cache, cancel, coverage, list};
use squeal_json::{Value, object};
use squeal_policy::{Kind, facts::PolicyFacts};
use squeal_store::repos::TestFileRef;
use squeal_wire::{
    Event, HostRunner, Launch,
    runner::{Closure, Environment, Session},
};
use std::{
    collections::BTreeMap,
    env,
    ffi::OsString,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub type Vars = BTreeMap<OsString, OsString>;
pub struct Runner {
    pub name: &'static str,
    pub files: Vec<TestFileRef>,
    pub environments: Vec<Environment>,
    pub host: Session,
    pub root: PathBuf,
    pub policy: Value,
    pub end: Instant,
    pub temp: tempfile::TempDir,
    pub node: PathBuf,
    pub cli: PathBuf,
    pub container: bool,
    pub target: Option<String>,
    vars: Vars,
    pub(super) prepare_budget: bool,
    pub(super) prepare_count: usize,
    prepared: Option<bool>,
}
fn cli() -> Result<PathBuf, String> {
    if let Some(path) = env::var_os("SQUEAL_RUNNER_HOST") {
        return PathBuf::from(path)
            .canonicalize()
            .map_err(|e| e.to_string());
    }
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    for dir in exe.ancestors().skip(1).take(4) {
        for path in [
            "dist/cli/runner-host.mjs",
            "dist/cli/squeal.mjs",
            "plugins/claude-code/dist/cli/squeal.mjs",
        ] {
            let p = dir.join(path);
            if p.is_file() {
                return Ok(p);
            }
        }
    }
    Err("no runner host bundle; set SQUEAL_RUNNER_HOST".into())
}
pub fn coverage_on(policy: &Value) -> bool {
    policy["complexity"]["enabled"].as_bool() == Some(true)
        && policy["coverage"]["enabled"].as_bool() == Some(true)
}
pub fn open(
    root: &Path,
    vars: &Vars,
    end: Instant,
    gate_children: Option<bool>,
) -> Result<Vec<Runner>, Stop> {
    Stop::left(end)?;
    let loaded = squeal_policy::load_policy(root);
    let facts = PolicyFacts::of(root, &loaded).map_err(|e| e.to_string())?;
    let mut policy = Value::Object(loaded.policy);
    let coverage = gate_children.is_some() || coverage_on(&policy);
    if let Some(children) = gate_children {
        let mut settings = policy["coverage"].clone();
        super::set(&mut settings, "children", children);
        super::set(&mut policy, "coverage", settings);
    }
    let mut runners = Vec::new();
    if facts.listing_runners().contains(&Kind::Vitest)
        && (squeal_policy::status::vitest_detected(root)
            || root.join("node_modules/vitest").exists())
    {
        runners.push(Runner::start(root, vars, end, &policy, None, coverage)?);
    }
    for project in list(&policy["nodeTest"]) {
        runners.push(Runner::start(
            root,
            vars,
            end,
            &policy,
            Some(project),
            coverage,
        )?)
    }
    Ok(runners)
}
impl Runner {
    fn start(
        root: &Path,
        vars: &Vars,
        end: Instant,
        policy: &Value,
        entry: Option<&Value>,
        coverage: bool,
    ) -> Result<Self, Stop> {
        let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
        let dir = temp.path().display().to_string();
        let node = env::var_os("SQUEAL_NODE")
            .map(PathBuf::from)
            .or_else(|| {
                env::split_paths(&env::var_os("PATH")?)
                    .map(|p| p.join("node"))
                    .find(|p| p.is_file())
            })
            .ok_or("node not found")?;
        let cli = cli()?;
        let launch = Launch {
            program: node.clone(),
            cli: cli.clone(),
            cwd: root.to_owned(),
            temp: temp.path().into(),
            env: vars.clone(),
            // As the stable: only node:test files give way here.
            nice: entry.map_or(0, |_| squeal_hosts::process::DEFAULT_NICE),
            sweeps: false,
        };
        let p = object! {"observe"=>policy["observe"]["runtimeInputs"].clone(),"exclude"=>policy["vitest"]["exclude"].clone(),"excludeProjects"=>policy["vitest"]["excludeProjects"].clone(),"coverage"=>coverage,"coverageChildren"=>policy["coverage"]["children"].clone(),"tierSize"=>policy["runner"]["tierSize"].clone(),"inputs"=>policy["inputs"].clone()};
        let (kind, options, name) = if let Some(e) = entry {
            (
                HostRunner::NodeTest,
                object! {"childEnv"=>object!{},"process"=>object!{"project"=>e.clone(),"tempDir"=>dir,"coverage"=>coverage}},
                "node-test",
            )
        } else {
            let provider = cli
                .parent()
                .and_then(Path::parent)
                .ok_or("invalid runner bundle")?
                .join("coverage/provider.mjs");
            (
                HostRunner::Vitest,
                object! {"childEnv"=>object!{},"coverage"=>object!{"provider"=>provider.display().to_string(),"tempDir"=>dir}},
                "vitest",
            )
        };
        let mut host = Session::from(squeal_wire::Client::start_interruptible(
            launch,
            kind,
            options,
            p,
            Stop::left(end)?,
            &crate::exec_ssh::INTERRUPTED,
        )?);
        let owner = std::thread::current();
        host.on_answer(std::sync::Arc::new(move || owner.unpark()));
        let files = cancel::wait(host.test_files(Stop::left(end)?)?, None)?;
        let environments = cancel::wait(host.environment(Stop::left(end)?)?, None)?;
        Stop::left(end)?;
        Ok(Self {
            name,
            files,
            environments,
            host,
            root: root.into(),
            policy: policy.clone(),
            end,
            temp,
            node,
            cli,
            prepare_budget: false,
            prepare_count: 0,
            prepared: None,
            vars: vars.clone(),
            target: entry.and_then(|p| p["container"].as_str().map(str::to_owned)),
            container: entry.is_some_and(|p| p["container"].as_str().is_some()),
        })
    }
    pub fn closure(&mut self, file: &TestFileRef) -> Result<Closure, Stop> {
        let c = cancel::wait(self.host.closure(file, Stop::left(self.end)?)?, None)?;
        Stop::left(self.end)?;
        Ok(c)
    }
    pub fn stored(&self, source: &Path, c: &Closure, coverage: bool) -> Option<Evidence> {
        cache::stored(self, source, c, coverage)
    }
    pub fn run(&mut self, file: &TestFileRef, collect: bool) -> Evidence {
        if self.container {
            return Evidence::unknown("in-container");
        }
        let left = self.end.saturating_duration_since(Instant::now());
        if cancel::interrupted() || left < Duration::from_secs(1) {
            return Stop::Budget.evidence();
        }
        let id = match squeal_ci::parts::uuid() {
            Ok(id) => id,
            Err(e) => return Evidence::unknown(e.to_string()),
        };
        let logs = self.temp.path().join(&id);
        if let Err(e) = std::fs::create_dir(&logs) {
            return Evidence::unknown(e.to_string());
        }
        let options = object! {"runId"=>&id,"logDir"=>logs.display().to_string(),"timeoutMs"=>left.as_millis() as i64};
        let report = self
            .host
            .run(std::slice::from_ref(file), options, left + cancel::GRACE)
            .and_then(|p| cancel::wait(p, Some(&mut self.host)));
        let mut result = match report {
            Ok(v) => Evidence::report(&v, file),
            Err(squeal_wire::ClientError::Lost {
                timed_out: true, ..
            }) => Evidence {
                end: "timeout",
                from: Some("run"),
                runs: 1,
                ..Evidence::default()
            },
            Err(e) => Evidence::unknown(e.to_string()),
        };
        while let Some(event) = self.host.try_event() {
            match event {
                Event::Coverage(w) if collect && result.done() && w["runId"] == id.as_str() => {
                    result.record = coverage::map(self, file, w)
                }
                Event::Note { text, .. } => eprintln!("squeal: {text}"),
                _ => (),
            }
        }
        if collect && result.end != "pass" {
            result.log = Some(logs);
        }
        result
    }
    pub fn close(self) {
        if cancel::interrupted() {
            return;
        }
        if let Err(e) = self.host.close(Duration::from_secs(3)) {
            eprintln!("squeal: {e}")
        }
    }
}
