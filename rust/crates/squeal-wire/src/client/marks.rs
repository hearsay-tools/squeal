//! Which mark the processes of a run carry (`leftovers`). The process runners
//! take one with each run. Vitest gives its workers the environment that it was
//! started with, so there it is one of the host, which runs one tier at a time.
use super::{HostRunner, Launch};
use crate::leftovers::{Mark, VARIABLE};
use squeal_json::{Value, object};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

pub(super) struct Marks {
    root: PathBuf,
    runner: HostRunner,
    host: Option<Mark>,
}
impl Marks {
    pub fn of(launch: &Launch, runner: HostRunner) -> Option<Self> {
        static HOSTS: AtomicUsize = AtomicUsize::new(1);
        let root = launch.sweeps.then(|| launch.cwd.clone())?;
        let host = (runner == HostRunner::Vitest).then(|| {
            Mark::of_host(
                &root,
                runner.as_str(),
                HOSTS.fetch_add(1, Ordering::Relaxed),
            )
        });
        Some(Self { root, runner, host })
    }
    pub fn host(&self) -> Option<&Mark> {
        self.host.as_ref()
    }
    pub fn run(&self, options: &Value) -> Mark {
        self.host.clone().unwrap_or_else(|| {
            let run = options["runId"].as_str().unwrap_or_default();
            Mark::of_run(&self.root, self.runner.as_str(), run)
        })
    }
}

/// Adds the mark to the environment that `options` gives to the tests.
pub(super) fn tell(options: &mut Value, mark: &Mark) {
    let Value::Object(options) = options else {
        return;
    };
    let mut env = options.get("childEnv").cloned().unwrap_or(object! {});
    if let Value::Object(env) = &mut env {
        env.insert(VARIABLE, mark.value());
    }
    options.insert("childEnv", env);
}
