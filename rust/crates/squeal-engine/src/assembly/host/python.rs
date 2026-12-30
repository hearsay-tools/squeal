use super::*;
pub(super) mod logs;
use squeal_hosts::pytest::{
    Project,
    environment::{self, read_environment_cancellable},
    run::{RunOptions, run_pytest},
};
use squeal_wire::leftovers::{Mark, VARIABLE};
use std::{ffi::OsStr, sync::mpsc::Receiver};
use worker::Request;

pub(super) fn string(v: &Value) -> io::Result<String> {
    v.as_str()
        .map(str::to_owned)
        .ok_or_else(|| io::Error::other("invalid project string"))
}
pub(super) fn project(v: &Value) -> io::Result<Project> {
    let list = |key: &str| {
        v[key]
            .as_array()
            .into_iter()
            .flatten()
            .map(string)
            .collect::<io::Result<_>>()
    };
    let mut project = Project {
        name: string(&v["name"])?,
        cwd: v
            .get("cwd")
            .map(string)
            .transpose()?
            .unwrap_or_default()
            .into(),
        python: v.get("python").map(string).transpose()?,
        args: list("args")?,
        include: list("include")?,
        exclude: list("exclude")?,
        slot_max: v["slots"]["max"].as_i64().map(|n| n as usize),
        tox_parallel_env: v["slots"]["toxParallelEnv"] == Value::Bool(true),
        ..Default::default()
    };
    for (name, value) in v["env"].as_object().unwrap().iter() {
        let name = name
            .as_str()
            .ok_or_else(|| io::Error::other("invalid pytest env name"))?;
        project.env.insert(name.into(), string(value)?);
    }
    Ok(project)
}
// Mirror pytest's activation, not the JS host's pin or a daemon-global PATH.
fn activated(tree: &WorktreeEnv, p: &Project, venv: &Path) -> io::Result<Arc<WorktreeEnv>> {
    let mut vars = tree.vars().clone();
    let foreign = ["VIRTUAL_ENV", "CONDA_PREFIX"]
        .into_iter()
        .filter_map(|k| vars.remove(OsStr::new(k)))
        .map(|p| PathBuf::from(p).join("bin"))
        .collect::<Vec<_>>();
    vars.remove(OsStr::new("PYTHONHOME"));
    if vars
        .get(OsStr::new("SQUEAL_OWN_COMPILE_CACHE"))
        .is_some_and(|s| s == "1")
    {
        vars.remove(OsStr::new("SQUEAL_OWN_COMPILE_CACHE"));
        vars.remove(OsStr::new("NODE_COMPILE_CACHE"));
    }
    for (k, v) in &p.env {
        vars.insert(k.into(), v.into());
    }
    let path = vars
        .get(OsStr::new("PATH"))
        .into_iter()
        .flat_map(std::env::split_paths)
        .filter(|p| !p.as_os_str().is_empty() && !foreign.contains(p));
    let path = std::env::join_paths(std::iter::once(venv.join("bin")).chain(path))
        .map_err(io::Error::other)?;
    vars.insert("PATH".into(), path);
    vars.insert("VIRTUAL_ENV".into(), venv.into());
    Ok(Arc::new(WorktreeEnv::new(
        tree.root().into(),
        tree.temp().into(),
        tree.home().into(),
        tree.git().into(),
        None,
        vars,
    )?))
}

/// What the last answer came from.
struct Selected<'a> {
    env: Arc<environment::Environment<'a>>,
    graph: graph::Packed,
    changes: Option<u64>,
}

fn discover<'a>(
    tree: &'a Arc<WorktreeEnv>,
    p: &'a Project,
    stop: &AtomicBool,
    changes: Option<u64>,
    selected: &mut Option<Selected<'a>>,
) -> io::Result<Discovery> {
    // Every run asks again when it ends. Without a change since, the answer is
    // the same and needs no Python (032-734).
    let same = selected.as_ref().filter(|old| {
        changes.is_some() && old.changes == changes && old.env.is_current().unwrap_or(false)
    });
    let mut remark = None;
    let (env, mut graph) = match same {
        Some(old) => (old.env.clone(), old.graph.unpack()),
        None => {
            let known = selected.as_ref().map(|old| &old.env.interpreter);
            let env = Arc::new(read_environment_cancellable(tree, p, known, Some(stop))?);
            if let Some(old) = selected.as_ref() {
                env.warm_from(&old.env);
            }
            let vars = activated(tree, p, &env.discovery.env)?;
            let graph = graph::local(&vars, p, &env, stop)?;
            remark = graph.note(&p.name, selected.as_ref().map(|old| &old.graph));
            *selected = Some(Selected {
                env: env.clone(),
                graph: graph.pack(),
                changes,
            });
            (env, graph)
        }
    };
    let producer = Producer {
        identity: Identity::pytest(&env.hash).linked(env.linked.clone()),
        env: activated(tree, p, &env.discovery.env)?,
    };
    let runner = env.runner_environment(std::mem::take(&mut graph.plugins));
    let mut discovery = graph.discovery(producer, runner);
    discovery.remark = remark;
    discovery.admission = Some(Arc::new(Admission::Python {
        tree: tree.clone(),
        project: p.clone(),
        hash: env.hash.clone(),
        fingerprint: Arc::from(env.fingerprint.as_str()),
        interpreter: env.interpreter.clone(),
    }));
    Ok(discovery)
}

pub(super) fn serve(
    tree: &Arc<WorktreeEnv>,
    v: &Value,
    nice: u8,
    rx: Receiver<Request>,
    stop: &AtomicBool,
) -> io::Result<()> {
    let p = &project(v)?;
    let mut selected = None;
    std::thread::scope(|runs| {
        for request in rx {
            match request {
                Request::Discover(asked, tx) => {
                    let _ = tx.send(discover(tree, p, stop, asked.changes, &mut selected));
                }
                // Beside a listing and other runs, in the environment it was sent for.
                Request::Run(job, tx) => {
                    let current = selected.as_ref().unwrap();
                    let env = current.env.clone();
                    let computed_plugins = current.graph.computed_plugins;
                    runs.spawn(move || {
                        let paths = job.files.iter().map(|f| f.path.clone()).collect::<Vec<_>>();
                        let mut pool = job.pool();
                        if let Some(max) = p.slot_max {
                            pool.concurrency = Some(job.workers.min(max));
                        }
                        let mark = Mark::of_run(tree.root(), "pytest", &job.run_id);
                        let output = logs::directory(&job, &p.name);
                        let options = RunOptions {
                            computed_plugins,
                            output: output.as_deref(),
                            child_env: [(VARIABLE.into(), mark.value().into())].into(),
                            pool,
                            nice,
                            batch_size: v["batchSize"].as_i64().unwrap_or(5) as usize,
                            ..Default::default()
                        };
                        let result = run_pytest(&env, &paths, &options);
                        mark.end(&job.cancel);
                        let result = result.map(|r| {
                            if r.moved {
                                report::Report::rekey(
                                    &job.files,
                                    r.failure
                                        .unwrap_or_else(|| "pytest environment moved".into()),
                                )
                            } else {
                                logs::finish(output.as_deref(), r)
                            }
                        });
                        let _ = tx.send(result);
                    });
                }
            }
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests;
