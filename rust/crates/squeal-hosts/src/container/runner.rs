use super::{
    DockerCli, Ready, RealDocker, Refusal,
    consent::{Target, admit},
    docker::Session,
};
use squeal_worktree::WorktreeEnv;
use std::{path::PathBuf, sync::atomic::AtomicBool};

/// The engine supplies existing absolute mount sources, never inferred from daemon globals.
pub struct ContainerOptions {
    pub worktree_id: String,
    pub target: String,
    pub runner: String,
    pub project: String,
    pub common_dir: PathBuf,
    pub bundle: PathBuf,
    pub cache: PathBuf,
    pub log_root: PathBuf,
}

pub struct ContainerRunner<'a> {
    pub(super) env: &'a WorktreeEnv,
    pub(super) opts: ContainerOptions,
    pub(super) cli: &'a dyn DockerCli,
    live: Option<(Target, Ready)>,
    pub probe_timeout_ms: u64,
    pub nice: u8,
}

impl<'a> ContainerRunner<'a> {
    pub fn new(env: &'a WorktreeEnv, opts: ContainerOptions) -> Self {
        Self {
            env,
            opts,
            cli: &RealDocker,
            live: None,
            probe_timeout_ms: 15_000,
            nice: 10,
        }
    }
    pub fn with_cli(mut self, cli: &'a dyn DockerCli) -> Self {
        self.cli = cli;
        self
    }

    pub fn preflight(&mut self, command: &str) -> Result<Ready, Refusal> {
        self.prepare(command, None)
    }

    fn prepare(&mut self, command: &str, cancel: Option<&AtomicBool>) -> Result<Ready, Refusal> {
        let target = match admit(self.env, &self.opts) {
            Ok(t) => t,
            Err(mut e) => {
                if let Err(cleanup) = self.close() {
                    e.append_cleanup(cleanup)
                }
                return Err(e);
            }
        };
        if self.live.as_ref().is_some_and(|(t, _)| t != &target) {
            self.close()?;
        }
        let session = Session {
            host: self,
            target: &target,
            cancel,
        };
        let ready = match session.start(command) {
            Ok(r) => r,
            Err(mut e) => {
                if let Err(cleanup) = self.close() {
                    e.append_cleanup(cleanup)
                }
                return Err(e);
            }
        };
        self.live = Some((target, ready.clone()));
        Ok(ready)
    }

    /// Request explicit shutdown to observe Docker errors; Drop is a bounded fallback.
    pub fn close(&mut self) -> Result<(), Refusal> {
        if let Some((target, ready)) = &self.live {
            Session {
                host: self,
                target,
                cancel: None,
            }
            .remove(&ready.id)?;
            self.live = None;
        }
        Ok(())
    }
}
impl Drop for ContainerRunner<'_> {
    fn drop(&mut self) {
        let _ = self.close();
    }
}
