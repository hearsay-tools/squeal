//! A command that stays in the container and talks over its pipes (032-888).
use super::{
    ContainerRunner, Ready, Refusal, State, docker::Session, guarded, verified::Look, wrapper,
};
use crate::process::group::piped;
use squeal_wire::leftovers::Mark;
use std::{process::Command, sync::atomic::AtomicBool, time::Duration};

/// The two signals and their waits, on a machine that is busy.
const SWEPT: Duration = Duration::from_secs(5);

impl ContainerRunner<'_> {
    /// The Docker client of `words`, not started, and the container it goes to:
    /// the selected one, as it is now. The command ends when its input closes.
    /// Killing the client does not end one that does not listen; `close` does.
    pub fn attach(
        &mut self,
        words: &[String],
        cancel: Option<&AtomicBool>,
    ) -> Result<(Command, Ready), Refusal> {
        let (target, ready) = self.unmoved(&words[0], cancel, Look::Full)?;
        let session = Session {
            host: self,
            target: &target,
            cancel,
        };
        let failed = |why: String| session.refusal(State::StartFailed, why);
        let mut operands = vec![ready.id.clone()];
        for word in words {
            operands.push(session.translate(word)?);
        }
        let operands: Vec<_> = operands.iter().map(String::as_str).collect();
        let workdir = format!("--workdir={}", target.workdir);
        let args = guarded("exec", &["--interactive", &workdir], &operands).map_err(failed)?;
        session.authorize()?;
        let command =
            piped(self.env, "docker", args).map_err(|e| failed(format!("docker exec: {e}")))?;
        Ok((command, ready))
    }

    /// The selected container, if nothing in it moved. `Rekey` if it did. The
    /// next `preflight` tells whether its target names another image by then.
    pub fn still_selected(
        &mut self,
        command: &str,
        cancel: Option<&AtomicBool>,
    ) -> Result<Ready, Refusal> {
        self.unmoved(command, cancel, Look::Inside)
            .map(|(_, ready)| ready)
    }

    /// Ends what a run of an attached command left behind, as `run_batch` does
    /// for its own. If nobody can tell whether it did, the container goes, and
    /// everything in it.
    pub fn end_left(&mut self, mark: &Mark, cancel: Option<&AtomicBool>) -> Result<(), Refusal> {
        let Some(script) = wrapper::sweep(mark) else {
            return self.close();
        };
        if let Some(v) = &mut self.verified
            && let Some(shell) = v.shell.take()
            && let (_, Some((shell, _))) = shell.ask(&script, "", SWEPT, cancel, || ())
        {
            v.shell = Some(shell);
            return Ok(());
        }
        let Some((target, id)) = self.live.clone() else {
            return Ok(());
        };
        let session = Session {
            host: self,
            target: &target,
            cancel,
        };
        match session.inside(&id, &["sh", "-c", &script]) {
            Ok(_) => Ok(()),
            Err(e) if e.state == State::Cancelled => Err(e),
            Err(_) => self.close(),
        }
    }
}
