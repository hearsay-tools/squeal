//! A command that stays in the container and talks over its pipes (032-888).
use super::{ContainerRunner, Ready, Refusal, State, docker::Session, guarded, verified::Look};
use crate::process::group::piped;
use std::{process::Command, sync::atomic::AtomicBool};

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
}
