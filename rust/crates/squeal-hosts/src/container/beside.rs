//! Commands in the selected container on other threads than its owner's: beside
//! each other, and beside what the owner asks there meanwhile (032-982).
use super::{
    Batch, ContainerOptions, ContainerReport, ContainerRunner, Cut, DockerCli, Ready, Refusal,
    consent::Target, docker::Session, verified::Look,
};
use squeal_worktree::WorktreeEnv;
use std::{
    sync::atomic::AtomicBool,
    thread,
    time::{Duration, Instant},
};

/// For the shell around a command whose processes were ended.
const ENDED: Duration = Duration::from_secs(1);
/// A command can start after its processes were looked for. So look again.
const AGAIN: Duration = Duration::from_millis(50);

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
        let (target, ready) = self.unmoved(command, cancel, Look::Full)?;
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

    /// Ends what was cut, and nothing else in the container. That goes only if
    /// the shell around the command does not say in time that it ended.
    pub fn end(&mut self, cut: &Cut) -> Result<(), Refusal> {
        let last = Instant::now() + ENDED;
        while self.owns(&cut.id) {
            self.end_left(&cut.mark, None)?;
            let again = Instant::now() + AGAIN;
            while !cut.ended() && Instant::now() < again {
                thread::sleep(Duration::from_millis(1));
            }
            if cut.ended() {
                return Ok(());
            }
            if last <= Instant::now() {
                return self.close();
            }
        }
        Ok(())
    }
}

impl Beside<'_> {
    /// After an error, or a report of one, the command can still go on in the
    /// container. The owner ends what was cut. Without a `Cut` it closes the
    /// container, and every other command in there ends.
    pub fn run(
        &self,
        batch: &Batch,
        cancel: Option<&AtomicBool>,
    ) -> Result<(ContainerReport, Option<Cut>), Refusal> {
        // It holds no container, so its end removes none.
        let mut host = ContainerRunner::new(self.env, self.opts.clone()).with_cli(self.cli);
        host.nice = self.nice;
        let session = Session {
            host: &host,
            target: &self.target,
            cancel,
        };
        let (report, cut) = session.execute(&self.ready.id, batch)?;
        let key = self.ready.key.clone();
        let report = ContainerReport::from_command(&self.opts.target, key, report);
        Ok((report, cut))
    }
}
