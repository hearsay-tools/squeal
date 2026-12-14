use super::{
    Batch, ContainerReport, DockerCli, Ready, RealDocker, Refusal, State,
    consent::{Target, admit},
    docker::Session,
};
use crate::process::command::HostOutcome;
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
    rekey: bool,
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
            rekey: false,
            probe_timeout_ms: 15_000,
            nice: 10,
        }
    }
    pub fn with_cli(mut self, cli: &'a dyn DockerCli) -> Self {
        self.cli = cli;
        self
    }

    pub fn preflight(&mut self, command: &str) -> Result<Ready, Refusal> {
        let ready = self.prepare(command, None)?;
        self.rekey = false;
        Ok(ready)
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

    /// A refusal is not a failed test. On `Rekey`, preflight again and select
    /// under the new key before resubmitting any files.
    pub fn run_batch(
        &mut self,
        batch: &Batch,
        cancel: Option<&AtomicBool>,
    ) -> Result<ContainerReport, Refusal> {
        let previous = self.live.clone();
        let ready = self.prepare(&batch.command, cancel)?;
        let (target, _) = self.live.as_ref().unwrap();
        if let Some((old, before)) = previous {
            self.rekey |= old != *target
                || before.launch_stamp != ready.launch_stamp
                || before.image.id != ready.image.id
                || before.key.descriptor != ready.key.descriptor
                || before.key.core.arch != ready.key.core.arch
                || before.key.core.platform != ready.key.core.platform;
        }
        if self.rekey {
            return Err(Refusal::new(
                State::Rekey,
                &self.opts.target,
                "its environment changed; the files are re-keyed before they run",
            ));
        }
        let session = Session {
            host: self,
            target,
            cancel,
        };
        let report = match session.execute(&ready.id, batch) {
            Ok(report) => report,
            Err(mut e) => {
                if let Err(cleanup) = self.close() {
                    e.append_cleanup(cleanup)
                }
                return Err(e);
            }
        };
        let mut result = ContainerReport::from_command(&self.opts.target, ready.key, report);
        // Killing the local docker client does not signal the daemon's exec.
        // Tear down the labelled container separately, outside the cancelled pool.
        if matches!(result.outcome, HostOutcome::Error(_)) {
            result.cleanup_error = self.close().err();
        }
        Ok(result)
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
