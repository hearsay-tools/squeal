//! Commands in the selected container on other threads than its owner's: beside
//! each other, and beside what the owner asks there meanwhile (032-982).
use super::{
    Batch, ContainerOptions, ContainerReport, ContainerRunner, DockerCli, Ready, Refusal,
    consent::Target, docker::Session, verified::Look,
};
use squeal_worktree::WorktreeEnv;
use std::sync::atomic::AtomicBool;

pub struct Beside<'a> {
    env: &'a WorktreeEnv,
    opts: ContainerOptions,
    cli: &'a dyn DockerCli,
    nice: u8,
    target: Target,
    pub ready: Ready,
}

impl<'a> ContainerRunner<'a> {
    /// The selected container as it is now, for a run of tests. `Rekey` if
    /// anything in it moved.
    pub fn beside(
        &mut self,
        command: &str,
        cancel: Option<&AtomicBool>,
    ) -> Result<Beside<'a>, Refusal> {
        self.looked(command, cancel, Look::Inside)
    }

    pub(super) fn looked(
        &mut self,
        command: &str,
        cancel: Option<&AtomicBool>,
        look: Look,
    ) -> Result<Beside<'a>, Refusal> {
        let (target, ready) = self.unmoved(command, cancel, look)?;
        Ok(Beside {
            env: self.env,
            opts: self.opts.clone(),
            cli: self.cli,
            nice: self.nice,
            target,
            ready,
        })
    }

    /// Whether this is still the container that commands go to.
    pub fn holds(&self, ready: &Ready) -> bool {
        self.owns(&ready.id)
    }
}

impl Beside<'_> {
    /// After an error, or a report of one, the command can still go on in the
    /// container: the owner closes it, and every other command in there ends.
    pub fn run(
        &self,
        batch: &Batch,
        cancel: Option<&AtomicBool>,
    ) -> Result<ContainerReport, Refusal> {
        // It holds no container, so its end removes none.
        let mut host = ContainerRunner::new(self.env, self.opts.clone()).with_cli(self.cli);
        host.nice = self.nice;
        let session = Session {
            host: &host,
            target: &self.target,
            cancel,
        };
        let report = session.execute(&self.ready.id, batch)?;
        let key = self.ready.key.clone();
        Ok(ContainerReport::from_command(
            &self.opts.target,
            key,
            report,
        ))
    }
}
