//! One worker owns one managed container. Only ContainerRunner may invoke
//! Docker: both preflight and each batch re-read the machine's live consent.
mod discover;
mod js;
mod kept;
mod mounted;
mod pytest;
use super::*;
use logs::RunLogs;
pub(in crate::assembly) use mounted::Proof;
use squeal_hosts::{
    container::{
        Batch, ContainerKey, ContainerOptions, ContainerReport, ContainerRunner, Ready, Refusal,
        State,
    },
    process::command::HostOutcome,
};
use std::{fs, sync::mpsc::Receiver};
use worker::{Job, Request};

struct Selection {
    ready: Ready,
    pytest: Option<Arc<Proof>>,
}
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
        result.and(scratch.cleanup_with_bytecode())
    })?))
}
fn refused(e: Refusal) -> io::Error {
    io::Error::other(format!("{:?}: {}", e.state, e.note))
}

// A linked worktree's .git file is not the common directory. Ask its git
// with the registration environment; never search the daemon's cwd or PATH.
fn git_dirs(tree: &WorktreeEnv, dir: &Path, stop: &AtomicBool) -> io::Result<(PathBuf, PathBuf)> {
    let cmd = ProcessCommand::new(
        tree.git(),
        [
            "rev-parse",
            "--path-format=absolute",
            "--git-common-dir",
            "--git-dir",
        ],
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
            "git directories: {:?}",
            report.outcome
        )));
    }
    let said = fs::read_to_string(cmd.stdout)?;
    let mut lines = said.lines();
    match (lines.next(), lines.next(), lines.next()) {
        (Some(common), Some(own), None) => Ok((common.into(), own.into())),
        _ => Err(io::Error::other("git named no two directories")),
    }
}

impl Target {
    fn serve(&self, tree: &Arc<WorktreeEnv>, dir: &Path, rx: Receiver<Request>) -> io::Result<()> {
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
        let (common_dir, git_dir) = git_dirs(tree, dir, &self.stop)?;
        let opts = ContainerOptions {
            worktree_id: squeal_keys::files::worktree_id(text(tree.root())?),
            target: target.clone(),
            runner: self.kind.as_str().into(),
            project: python::string(&self.project["name"])?,
            common_dir,
            git_dir,
            bundle,
            cache,
            log_root,
        };
        let mut runner = ContainerRunner::new(tree, opts);
        runner.probe_timeout_ms = self.budget.min(15000);
        runner.nice = self.nice;
        let mut selected = None;
        let mut listed = discover::Listed::default();
        for request in rx {
            match request {
                Request::Discover(asked, tx) => {
                    let result = self
                        .discover(tree, &mut runner, dir, &asked, &mut listed)
                        .and_then(|(mut discovery, ready)| {
                            let admission = runner
                                .admission()
                                .ok_or_else(|| io::Error::other("missing container admission"))?;
                            discovery.admission = Some(Arc::new(Admission::Container(
                                tree.clone(),
                                admission,
                                ready.pytest.clone(),
                            )));
                            discovery.remark = listed.remark(self);
                            selected = Some(ready);
                            Ok(discovery)
                        });
                    let _ = tx.send(result);
                }
                Request::Run(job, tx) => {
                    let ready = selected.as_ref().unwrap();
                    let result = self
                        .run(tree, &mut runner, ready, dir, &job, &mut listed)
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
        ready: &Selection,
        dir: &Path,
        job: &Job,
        listed: &mut discover::Listed,
    ) -> io::Result<Value> {
        let scratch = RunLogs::create(&dir.join("logs"))?;
        let result = if self.kind == HostRunner::Pytest {
            pytest::run(tree, runner, ready, dir, &scratch.path, &self.project, job)
        } else {
            let mut place = listed.place(tree, runner, dir);
            match place
                .1
                .run(self, &mut place.0, &ready.ready, &scratch.path, job)
            {
                // Lost with its host. The files get a host of their own.
                Ok(None) => self.js_run(tree, runner, &ready.ready, &scratch.path, job),
                Ok(Some(value)) => Ok(value),
                Err(e) => Err(e),
            }
        };
        scratch.cleanup_with_bytecode()?;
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
            // Only a runner that froze its evidence can report a partial cut.
            let cut = batch.before_signal.is_some() && (r.expired || r.cancelled);
            if !cut && matches!(r.outcome, HostOutcome::Error(_)) {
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
        Err(e) => not_run(e, job).map(Err),
    }
}
/// The report of files that did not run, or whose run counts for nothing.
fn not_run(why: Refusal, job: &Job) -> io::Result<Value> {
    match why.state {
        State::Rekey => Ok(report::Report::rekey(&job.files, why.note)),
        State::Cancelled => Ok(report::Report::default().finish()),
        _ => Err(refused(why)),
    }
}
