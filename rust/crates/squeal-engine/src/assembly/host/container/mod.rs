//! One worker owns one managed container. Only ContainerRunner may invoke
//! Docker: both preflight and each batch re-read the machine's live consent.
mod js;
mod pytest;
use super::*;
use logs::RunLogs;
use squeal_hosts::{
    container::{Batch, ContainerOptions, ContainerReport, ContainerRunner, Ready, Refusal, State},
    process::command::HostOutcome,
};
use std::{fs, sync::mpsc::Receiver};
use worker::{Job, Request};

struct Target {
    project: Value,
    kind: HostRunner,
    policy: Value,
    cli: PathBuf,
    budget: u64,
    nice: u8,
    stop: Arc<AtomicBool>,
}

pub(super) fn start(
    reg: &Registration,
    tree: Arc<WorktreeEnv>,
    kind: HostRunner,
    project: Value,
    policy: Value,
    nice: u8,
) -> io::Result<Host> {
    let cli = reg.cli.clone();
    let budget = reg.call_timeout.as_millis() as u64;
    Ok(Host::Container(Worker::start(move |rx, stop| {
        let target = Target {
            project,
            kind,
            policy,
            cli,
            budget,
            stop,
            nice,
        };

        let scratch = RunLogs::create(tree.temp())?;
        let result = target.serve(&tree, &scratch.path, rx);
        result.and(scratch.cleanup())
    })?))
}
fn refused(e: Refusal) -> io::Error {
    io::Error::other(format!("{:?}: {}", e.state, e.note))
}

// A linked worktree's .git file is not the common directory. Ask its git
// with the registration environment; never search the daemon's cwd or PATH.
fn common_dir(tree: &WorktreeEnv, dir: &Path, stop: &AtomicBool) -> io::Result<PathBuf> {
    let cmd = ProcessCommand::new(
        tree.git(),
        ["rev-parse", "--path-format=absolute", "--git-common-dir"],
        dir.join("git.out"),
        dir.join("git.err"),
    );
    let report = GenericProcessHost::new(tree).run(
        &cmd,
        &ProcessPoolOptions {
            timeout_ms: Some(5000),
            cancel: Some(stop),
            kill_grace_ms: 50,
            ..Default::default()
        },
    );
    if report.outcome != HostOutcome::Pass {
        return Err(io::Error::other(format!(
            "git common dir: {:?}",
            report.outcome
        )));
    }
    let path = fs::read_to_string(cmd.stdout)?;
    Ok(path.strip_suffix('\n').unwrap_or(&path).into())
}

impl Target {
    fn serve(&self, tree: &WorktreeEnv, dir: &Path, rx: Receiver<Request>) -> io::Result<()> {
        let target = python::string(&self.project["container"])?;
        let cache = dir.join("cache");
        let log_root = dir.join("logs");
        fs::create_dir(&cache)?;
        fs::create_dir(&log_root)?;
        let bundle = if self.kind == HostRunner::Pytest {
            let runtime = dir.join("pytest");
            fs::create_dir(&runtime)?;
            pytest::runtime(&runtime)?;
            runtime
        } else {
            self.cli
                .canonicalize()?
                .parent()
                .and_then(Path::parent)
                .ok_or_else(|| io::Error::other("missing JS bundle directory"))?
                .to_owned()
        };
        let opts = ContainerOptions {
            worktree_id: squeal_keys::files::worktree_id(text(tree.root())?),
            target: target.clone(),
            runner: self.kind.as_str().into(),
            project: python::string(&self.project["name"])?,
            common_dir: common_dir(tree, dir, &self.stop)?,
            bundle,
            cache,
            log_root,
        };
        let mut runner = ContainerRunner::new(tree, opts);
        runner.probe_timeout_ms = self.budget.min(15000);
        runner.nice = self.nice;
        let mut selected = None;
        for request in rx {
            match request {
                Request::Discover(tx) => {
                    let result = self
                        .discover(tree, &mut runner, dir)
                        .map(|(discovery, ready)| {
                            selected = Some(ready);
                            discovery
                        });
                    let _ = tx.send(result);
                }
                Request::Run(job, tx) => {
                    let ready = selected.as_ref().unwrap();
                    let result = self
                        .run(tree, &mut runner, ready, dir, &job)
                        .and_then(|value| {
                            let Value::Object(mut fields) = value else {
                                return Err(io::Error::other("bad container report"));
                            };
                            fields.insert("remote", format!("container {target}"));
                            Ok(Value::Object(fields))
                        });
                    let _ = tx.send(result);
                }
            }
        }
        runner.close().map_err(refused)
    }
    fn discover(
        &self,
        tree: &WorktreeEnv,
        runner: &mut ContainerRunner<'_>,
        dir: &Path,
    ) -> io::Result<(Discovery, Ready)> {
        if self.kind != HostRunner::Pytest {
            let scratch = RunLogs::create(&dir.join("logs"))?;
            let result = self.js_discover(tree, runner, &scratch.path);
            scratch.cleanup()?;
            return result;
        }
        let p = python::project(&self.project)?;
        let command = pytest::command(tree, &p)?;
        let ready = runner
            .preflight_cancellable(&command, Some(&self.stop))
            .map_err(refused)?;
        let producer = self.producer(tree, &ready)?;
        let scratch = RunLogs::create(&dir.join("logs"))?;
        let graph = graph::build(&producer.env, &p, None, &scratch.path, |args, out, err| {
            let mut batch = Batch::new(&command, out.into(), err.into(), self.budget);
            batch.args = args;
            let report = runner
                .run_batch(&batch, Some(&self.stop))
                .map_err(refused)?;
            if let Some(error) = report.cleanup_error {
                return Err(refused(error));
            }
            if report.outcome != HostOutcome::Pass {
                return Err(io::Error::other(format!(
                    "container pytest graph: {:?}",
                    report.outcome
                )));
            }
            Ok(())
        });
        scratch.cleanup()?;
        let mut graph = graph?;
        let mut env = RunnerEnvironment {
            project: p.name.clone(),
            runner_name: "pytest".into(),
            runner_version: "container".into(),
            adapter_version: "4".into(),
            resolved_config: squeal_json::to_string(&self.project),
            files: std::mem::take(&mut graph.plugins),
        };
        if let Some(config) =
            squeal_hosts::pytest::environment::find_config(tree.root(), &p.directory(tree)?)?
        {
            env.files.push(
                text(
                    config
                        .path
                        .strip_prefix(tree.root())
                        .map_err(io::Error::other)?,
                )?
                .into(),
            );
        }
        ready.key.apply(&mut env);
        Ok((graph.discovery(producer, env), ready))
    }
    fn producer(&self, tree: &WorktreeEnv, ready: &Ready) -> io::Result<Producer> {
        let core = &ready.key.core;
        let mut vars = std::collections::BTreeMap::new();
        for entry in &ready.image.env {
            if let Some((k, v)) = entry.split_once('=') {
                vars.insert(k.into(), v.into());
            }
        }
        vars.insert("HOME".into(), "/tmp".into());
        for pair in ready.key.descriptor["env"].as_array().unwrap() {
            vars.insert(
                python::string(&pair[0])?.into(),
                python::string(&pair[1])?.into(),
            );
        }
        if let Some(env) = self.project["env"].as_object() {
            for (key, value) in env.iter() {
                vars.insert(
                    key.as_str()
                        .ok_or_else(|| io::Error::other("invalid project env"))?
                        .into(),
                    python::string(value)?.into(),
                );
            }
        }
        let env = WorktreeEnv::new(
            tree.root().into(),
            "/tmp".into(),
            "/tmp".into(),
            tree.git().into(),
            None,
            vars,
        )?;
        Ok(Producer {
            identity: Identity::container(&core.node_version, &core.platform, &core.arch)?,
            env: env.into(),
        })
    }
    fn run(
        &self,
        tree: &WorktreeEnv,
        runner: &mut ContainerRunner<'_>,
        ready: &Ready,
        dir: &Path,
        job: &Job,
    ) -> io::Result<Value> {
        let scratch = RunLogs::create(&dir.join("logs"))?;
        let result = if self.kind == HostRunner::Pytest {
            pytest::run(tree, runner, ready, dir, &scratch.path, &self.project, job)
        } else {
            self.js_run(tree, runner, ready, &scratch.path, job)
        };
        scratch.cleanup()?;
        result
    }
}

fn execute(
    runner: &mut ContainerRunner<'_>,
    batch: &Batch,
    job: &Job,
) -> io::Result<Result<ContainerReport, Value>> {
    match runner.run_batch(batch, Some(&job.cancel)) {
        Ok(mut r) => {
            if let Some(e) = r.cleanup_error.take() {
                return Err(refused(e));
            }
            if matches!(r.outcome, HostOutcome::Error(_)) {
                let mut report = report::Report::default();
                report.command(
                    &job.files[0],
                    r.outcome,
                    r.expired,
                    r.cancelled,
                    Duration::ZERO,
                );
                return Ok(Err(report.finish()));
            }
            Ok(Ok(r))
        }
        Err(e) if e.state == State::Rekey => Ok(Err(report::Report::rekey(&job.files, e.note))),
        Err(e) if e.state == State::Cancelled => Ok(Err(report::Report::default().finish())),
        Err(e) => Err(refused(e)),
    }
}
