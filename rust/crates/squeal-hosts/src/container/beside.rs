//! Commands in the selected container on other threads than its owner's: beside
//! each other, and beside what the owner asks there meanwhile (032-982).
use super::{
    Batch, ContainerOptions, ContainerReport, ContainerRunner, Cut, DockerCli, Ready, Refusal,
    consent::Target, docker::Session, shell::Shell, verified::Look,
};
use crate::process::command::CommandReport;
use squeal_worktree::WorktreeEnv;
use std::{
    sync::{Arc, Mutex, atomic::AtomicBool},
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
    /// None if no shell answers in this container.
    spare: Option<Spare>,
}

/// The shell of the last run in a start of a container, for the next run. The
/// runs beside that one had shells of their own, which went with them.
pub(super) type Spare = Arc<Mutex<Option<Shell>>>;

impl<'a> ContainerRunner<'a> {
    /// The selected container as it is now, for a run of tests. `Rekey` if
    /// anything in it moved.
    pub fn beside(
        &mut self,
        command: &str,
        cancel: Option<&AtomicBool>,
    ) -> Result<Beside<'a>, Refusal> {
        let (target, ready) = self.unmoved(command, cancel, Look::Full)?;
        let answers = self.verified.as_ref().filter(|v| v.shell.is_some());
        Ok(Beside {
            env: self.env,
            opts: self.opts.clone(),
            cli: self.cli,
            nice: self.nice,
            target,
            ready,
            spare: answers.map(|v| v.spare.clone()),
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
        self.session(cancel, |s| s.execute(&self.ready.id, batch))
    }

    /// The same over a shell that stays open for the next one, if they answer
    /// there. What the command prints is in its logs when it ended.
    pub fn run_open(
        &self,
        batch: &Batch,
        cancel: Option<&AtomicBool>,
    ) -> Result<(ContainerReport, Option<Cut>), Refusal> {
        let id = &self.ready.id;
        self.session(cancel, |session| {
            let kept = |spare: &Spare| spare.lock().unwrap().take().filter(Shell::idle);
            let shell = (self.spare.as_ref())
                .and_then(|spare| kept(spare).or_else(|| session.open_shell(id)));
            let Some(shell) = shell else {
                return session.execute(id, batch);
            };
            let (report, shell, cut) = session.execute_in(shell, id, batch)?;
            if let (Some(spare), Some(shell)) = (&self.spare, shell) {
                spare.lock().unwrap().get_or_insert(shell);
            }
            Ok((report, cut))
        })
    }

    fn session(
        &self,
        cancel: Option<&AtomicBool>,
        run: impl FnOnce(&Session<'_, '_>) -> Result<(CommandReport, Option<Cut>), Refusal>,
    ) -> Result<(ContainerReport, Option<Cut>), Refusal> {
        // It holds no container, so its end removes none.
        let mut host = ContainerRunner::new(self.env, self.opts.clone()).with_cli(self.cli);
        host.nice = self.nice;
        let (report, cut) = run(&Session {
            host: &host,
            target: &self.target,
            cancel,
        })?;
        let key = self.ready.key.clone();
        let report = ContainerReport::from_command(&self.opts.target, key, report);
        Ok((report, cut))
    }
}
