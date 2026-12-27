use super::{
    Batch, ContainerReport, DockerCli, Ready, RealDocker, Refusal, State,
    consent::{Target, admit},
    docker::Session,
    verified::{Look, Lost, Verified},
};
use crate::process::command::HostOutcome;
use squeal_worktree::WorktreeEnv;
use std::{path::PathBuf, sync::atomic::AtomicBool};

/// The engine supplies existing absolute mount sources, never inferred from daemon globals.
#[derive(Clone)]
pub struct ContainerOptions {
    pub worktree_id: String,
    pub target: String,
    pub runner: String,
    pub project: String,
    pub common_dir: PathBuf,
    /// Git's own folder of this worktree.
    pub git_dir: PathBuf,
    pub bundle: PathBuf,
    pub cache: PathBuf,
    pub log_root: PathBuf,
}

/// An immutable admission, independent of the lifetime of the running
/// container. Comparing it authorizes inspect only, never creation or exec.
#[derive(Clone)]
pub struct Admission {
    options: ContainerOptions,
    target: Target,
    image: String,
}
impl Admission {
    pub fn is_current(
        &self,
        tree: &WorktreeEnv,
        cancel: &AtomicBool,
        timeout_ms: u64,
    ) -> Result<bool, Refusal> {
        let mut host = ContainerRunner::new(tree, self.options.clone());
        host.probe_timeout_ms = timeout_ms.min(host.probe_timeout_ms);
        let session = Session {
            host: &host,
            target: &self.target,
            cancel: Some(cancel),
        };
        let image = session.inspect(&self.target.image)?;
        session.authorize()?;
        Ok(image.id == self.image)
    }
}

pub struct ContainerRunner<'a> {
    pub(super) env: &'a WorktreeEnv,
    pub(super) opts: ContainerOptions,
    pub(super) cli: &'a dyn DockerCli,
    pub(super) live: Option<(Target, String)>,
    pending_launch: Option<(Target, String)>,
    retiring: bool,
    // Selection outlives a refused start or a container torn down after a timeout.
    selected: Option<(Target, Ready)>,
    pub(super) verified: Option<Verified>,
    pub(super) lost: Lost,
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
            pending_launch: None,
            retiring: false,
            selected: None,
            verified: None,
            lost: Lost::default(),
            probe_timeout_ms: 15_000,
            nice: 10,
        }
    }
    pub fn with_cli(mut self, cli: &'a dyn DockerCli) -> Self {
        self.cli = cli;
        self
    }

    pub(super) fn owns(&self, id: &str) -> bool {
        self.live.as_ref().is_some_and(|(_, live)| live == id)
    }

    pub fn admission(&self) -> Option<Admission> {
        let (target, ready) = self.selected.as_ref()?;
        Some(Admission {
            options: self.opts.clone(),
            target: target.clone(),
            image: ready.image.id.clone(),
        })
    }
    pub fn preflight(&mut self, command: &str) -> Result<Ready, Refusal> {
        self.preflight_cancellable(command, None)
    }
    pub fn preflight_cancellable(
        &mut self,
        command: &str,
        cancel: Option<&AtomicBool>,
    ) -> Result<Ready, Refusal> {
        let (target, ready) = self.prepare(command, cancel, Look::Full)?;
        self.selected = Some((target, ready.clone()));
        Ok(ready)
    }

    fn prepare(
        &mut self,
        command: &str,
        cancel: Option<&AtomicBool>,
        look: Look,
    ) -> Result<(Target, Ready), Refusal> {
        if self.retiring {
            self.close()?;
        }
        let result = self.open(command, cancel, look);
        if let Err(mut e) = result {
            if let Err(cleanup) = self.close() {
                e.append_cleanup(cleanup)
            }
            return Err(e);
        }
        result
    }

    fn open(
        &mut self,
        command: &str,
        cancel: Option<&AtomicBool>,
        look: Look,
    ) -> Result<(Target, Ready), Refusal> {
        let target = admit(self.env, &self.opts)?;
        if self.live.as_ref().is_some_and(|(t, _)| t != &target) {
            self.close()?;
        }
        if let Some(ready) = self.still_verified(&target, command, cancel, look)? {
            return Ok((target, ready));
        }
        self.verified = None;
        let mut pending = None;
        let launched = Session {
            host: self,
            target: &target,
            cancel,
        }
        .start(&mut pending);
        self.pending_launch = pending.map(|name| (target.clone(), name));
        let (image, id, launch_stamp) = launched?;
        // Own cleanup even if the mount or key probes fail.
        self.live = Some((target.clone(), id.clone()));
        let look = self.first_look(&target, &id, cancel)?;
        let session = Session {
            host: self,
            target: &target,
            cancel,
        };
        session.verify(&id, command)?;
        let contents = session.contents(&id, command)?;
        let key = session.key(&image, &contents)?;
        let ready = Ready {
            id,
            image,
            key,
            workdir: target.workdir.clone(),
            launch_stamp,
            program: contents.program,
        };
        if let Some(look) = look {
            self.verified_as(look, command, &ready);
        }
        Ok((target, ready))
    }

    /// The container of this moment, if it is the one that was selected.
    pub(super) fn unmoved(
        &mut self,
        command: &str,
        cancel: Option<&AtomicBool>,
        look: Look,
    ) -> Result<(Target, Ready), Refusal> {
        let (target, ready) = self.prepare(command, cancel, look)?;
        let (old, before) = self
            .selected
            .get_or_insert_with(|| (target.clone(), ready.clone()));
        if *old != target
            || before.launch_stamp != ready.launch_stamp
            || before.image.id != ready.image.id
            || before.key.descriptor != ready.key.descriptor
            || before.key.core.arch != ready.key.core.arch
            || before.key.core.platform != ready.key.core.platform
        {
            return Err(Refusal::new(
                State::Rekey,
                &self.opts.target,
                "its environment changed; the files are re-keyed before they run",
            ));
        }
        Ok((target, ready))
    }

    /// A refusal is not a failed test. On `Rekey`, preflight again and select
    /// under the new key before resubmitting any files.
    pub fn run_batch(
        &mut self,
        batch: &Batch,
        cancel: Option<&AtomicBool>,
    ) -> Result<ContainerReport, Refusal> {
        crate::trace("batch-begin");
        let (target, ready) = self.unmoved(&batch.command, cancel, Look::Full)?;
        let session = Session {
            host: self,
            target: &target,
            cancel,
        };
        crate::trace("exec-begin");
        let report = match session.execute(&ready.id, batch) {
            Ok(report) => report,
            Err(mut e) => {
                if let Err(cleanup) = self.close() {
                    e.append_cleanup(cleanup)
                }
                return Err(e);
            }
        };
        crate::trace("exec-end");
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
        self.retiring = true;
        self.remove_live()?;
        if let Some((target, name)) = &self.pending_launch {
            let id = Session {
                host: self,
                target,
                cancel: None,
            }
            .find_launch(name)?;
            // Keep the exact ID even if removal fails and the request's
            // receiver has gone. Worker shutdown retries and reports it.
            self.live = id.map(|id| (target.clone(), id));
            self.pending_launch = None;
            self.remove_live()?;
        }
        self.retiring = false;
        Ok(())
    }

    fn remove_live(&mut self) -> Result<(), Refusal> {
        if let Some((target, id)) = &self.live {
            Session {
                host: self,
                target,
                cancel: None,
            }
            .remove(id)?;
            self.live = None;
            self.verified = None;
        }
        Ok(())
    }
}
impl Drop for ContainerRunner<'_> {
    fn drop(&mut self) {
        let _ = self.close();
    }
}
