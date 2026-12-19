//! One isolated protocol-1 session per adapter. Only completed files give evidence.
use super::{cache, coverage, list};
use squeal_code_pass::store::CoverageRecord;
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
}
#[derive(Default)]
pub struct Evidence {
    pub end: &'static str,
    pub why: Option<String>,
    pub from: Option<&'static str>,
    pub failures: Vec<Value>,
    pub skipped: bool,
    pub record: Option<CoverageRecord>,
    pub runs: i64,
}
impl Evidence {
    pub fn unknown(reason: impl Into<String>) -> Self {
        Self {
            end: "unknown",
            why: Some(reason.into()),
            ..Self::default()
        }
    }
    pub fn done(&self) -> bool {
        matches!(self.end, "pass" | "fail")
    }
    fn report(report: &Value, file: &TestFileRef) -> Self {
        let mut out = Self {
            from: Some("run"),
            runs: 1,
            ..Self::default()
        };
        if !list(&report["completedFiles"])
            .iter()
            .any(|r| TestFileRef::from_json(r).as_ref() == Some(file))
        {
            if report["end"] == "timed-out" {
                out.end = "timeout"
            } else {
                out.end = "unknown";
                out.why = Some(
                    report["failure"]
                        .as_str()
                        .unwrap_or("the file did not finish")
                        .into(),
                )
            }
            return out;
        }
        for failure in list(&report["fileErrors"]) {
            if TestFileRef::from_json(&failure["testFile"]).as_ref() == Some(file) {
                out.failures.push(
                    object! {"test"=>"(file-level error)","errors"=>failure["errors"].clone()},
                );
            }
        }
        for r in list(&report["results"]) {
            let check = &r["check"];
            if check["project"] != file.project.as_str() || check["testPath"] != file.path.as_str()
            {
                continue;
            }
            out.skipped |= r["outcome"] == "skip";
            if r["outcome"] == "fail" {
                out.failures
                    .push(object! {"test"=>check["fullName"].clone(),"errors"=>r["errors"].clone()})
            }
        }
        out.end = if out.failures.is_empty() {
            "pass"
        } else {
            "fail"
        };
        out
    }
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
) -> Result<Vec<Runner>, String> {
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
    if facts.listing_runners().contains(&Kind::Vitest) && root.join("node_modules/vitest").exists()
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
    ) -> Result<Self, String> {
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
                .unwrap()
                .parent()
                .unwrap()
                .join("coverage/provider.mjs");
            (
                HostRunner::Vitest,
                object! {"childEnv"=>object!{},"coverage"=>object!{"provider"=>provider.display().to_string(),"tempDir"=>dir}},
                "vitest",
            )
        };
        let wait = || end.saturating_duration_since(Instant::now());
        let mut host =
            Session::start(launch, kind, options, p, wait()).map_err(|e| e.to_string())?;
        let files = host
            .test_files(wait())
            .and_then(|p| p.wait())
            .map_err(|e| e.to_string())?;
        let environments = host
            .environment(wait())
            .and_then(|p| p.wait())
            .map_err(|e| e.to_string())?;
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
            container: entry.is_some_and(|p| p["container"].as_str().is_some()),
        })
    }
    pub fn closure(&mut self, file: &TestFileRef) -> Option<Closure> {
        self.host
            .closure(file, self.end.saturating_duration_since(Instant::now()))
            .and_then(|p| p.wait())
            .ok()
    }
    pub fn stored(&self, source: &Path, c: &Closure, coverage: bool) -> Option<Evidence> {
        cache::stored(self, source, c, coverage)
    }
    pub fn run(&mut self, file: &TestFileRef, collect: bool) -> Evidence {
        if self.container {
            return Evidence::unknown("in-container");
        }
        let left = self.end.saturating_duration_since(Instant::now());
        if left < Duration::from_secs(1) {
            return Evidence::unknown("not run (budget)");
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
            .run(std::slice::from_ref(file), options, left)
            .and_then(|p| p.wait());
        let mut result = match report {
            Ok(v) => Evidence::report(&v, file),
            Err(_) if Instant::now() >= self.end => Evidence {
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
        result
    }
    pub fn close(self) {
        if let Err(e) = self.host.close(Duration::from_secs(3)) {
            eprintln!("squeal: {e}")
        }
    }
}
impl Runner {
    pub fn prepare(
        &self,
        project: &str,
        policy: Option<&squeal_json::Object>,
        reports: &mut Vec<Value>,
    ) -> bool {
        if self.name != "node-test" || self.container {
            return true;
        }
        let entry = |p: &Value| p["name"] == project;
        let Some(current) = list(&self.policy["nodeTest"]).iter().find(|p| entry(p)) else {
            return false;
        };
        let base = policy
            .and_then(|p| p.get("nodeTest"))
            .unwrap_or(&self.policy["nodeTest"]);
        let declared = list(base)
            .iter()
            .find(|p| entry(p))
            .and_then(|p| p.get("prepare"));
        let Some(prepare) = declared.or_else(|| current.get("prepare")) else {
            return true;
        };
        let args = super::strings(&prepare["command"]);
        if args.is_empty() {
            return false;
        }
        let start = Instant::now();
        let until = prepare["timeoutSeconds"]
            .as_i64()
            .map_or(self.end, |s| self.end.min(super::deadline(s)));
        let outcome = if declared.is_none() {
            "not-at-base"
        } else {
            let mut cmd = std::process::Command::new(&args[0]);
            cmd.args(&args[1..])
                .current_dir(self.root.join(current["cwd"].as_str().unwrap_or(".")))
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null());
            if let Some(o) = current["env"].as_object() {
                for (k, v) in o.iter() {
                    if let Some(value) = v.as_str() {
                        cmd.env(k.to_string(), value);
                    }
                }
            }
            match super::bounded(&mut cmd, until) {
                Ok(()) => "passed",
                Err(_) if Instant::now() >= until => "timed-out",
                Err(_) => "failed",
            }
        };
        reports.push(object!{"project"=>project,"command"=>args,"outcome"=>outcome,"exit"=>(outcome=="passed").then_some(0i64),"durationMs"=>declared.is_some().then(||start.elapsed().as_millis() as i64),"notRun"=>Vec::<String>::new()});
        outcome == "passed"
    }
}
