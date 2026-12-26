//! A container that passed every check answers one question before the next
//! command: is it the same start of the same container, does its target still
//! name the same image, and does the host still have the worktree that it
//! mounts? Anything else, and any doubt, is checked in full again (032-888).
//! What can change inside while it runs is asked anew each time.
use super::{
    ContainerRunner, Ready, Refusal, State, consent::Target, docker::Session, preflight::node,
};
use squeal_json::{Value, parse};
use std::sync::atomic::AtomicBool;

pub(super) struct Verified {
    /// When this container started. A restart keeps its ID.
    started: String,
    /// The mounted worktree.
    root: String,
    command: String,
    ready: Ready,
}

impl Session<'_, '_> {
    /// The start of a running container, and what the target's image is now.
    fn look(&self, id: &str) -> Result<Option<(String, Value)>, Refusal> {
        let text = self.probe(
            "inspect",
            &["--format={{json .}}"],
            &["--", id, &self.target.image],
        )?;
        let mut lines = text.lines().map(parse);
        let (Some(Ok(container)), Some(Ok(image)), None) =
            (lines.next(), lines.next(), lines.next())
        else {
            return Ok(None);
        };
        let state = &container["State"];
        let started = state["StartedAt"].as_str().filter(|s| !s.is_empty());
        // A container can have the name of an image. It has no such ID.
        Ok((container["Id"] == id && state["Status"] == "running")
            .then(|| started.map(|s| (s.to_owned(), image)))
            .flatten())
    }
}

/// A cancelled question is an answer; one that fails is only no answer.
fn unless_cancelled<T>(answer: Result<Option<T>, Refusal>) -> Result<Option<T>, Refusal> {
    match answer {
        Err(e) if e.state != State::Cancelled => Ok(None),
        answer => answer,
    }
}

impl ContainerRunner<'_> {
    /// What a later look has to find again. Ask before the full checks, so that
    /// a restart during them shows.
    pub(super) fn first_look(
        &self,
        target: &Target,
        id: &str,
        cancel: Option<&AtomicBool>,
    ) -> Result<Option<(String, String)>, Refusal> {
        let Some(root) = node(self.env.root()) else {
            return Ok(None);
        };
        let look = Session {
            host: self,
            target,
            cancel,
        }
        .look(id);
        Ok(unless_cancelled(look)?.map(|(started, _)| (started, root)))
    }

    pub(super) fn verified_as(&mut self, look: (String, String), command: &str, ready: &Ready) {
        let (started, root) = look;
        self.verified = Some(Verified {
            started,
            root,
            command: command.to_owned(),
            ready: ready.clone(),
        });
    }

    /// The container that passed every check for this command and is still as
    /// it was then, with the key of this moment.
    pub(super) fn still_verified(
        &self,
        target: &Target,
        command: &str,
        cancel: Option<&AtomicBool>,
    ) -> Result<Option<Ready>, Refusal> {
        let Some(v) = &self.verified else {
            return Ok(None);
        };
        let live = self.live.as_ref();
        if live.is_none_or(|(t, id)| t != target || *id != v.ready.id)
            || v.command != command
            || node(self.env.root()).as_ref() != Some(&v.root)
        {
            return Ok(None);
        }
        let session = Session {
            host: self,
            target,
            cancel,
        };
        let again = || {
            let Some((started, image)) = session.look(&v.ready.id)? else {
                return Ok(None);
            };
            let image = session.image_info(&image)?;
            if started != v.started || image.id != v.ready.image.id {
                return Ok(None);
            }
            let contents = session.contents(&v.ready.id, command)?;
            let key = session.key(&image, &contents)?;
            session.authorize()?;
            Ok(Some(Ready {
                key,
                image,
                program: contents.program,
                ..v.ready.clone()
            }))
        };
        unless_cancelled(again())
    }
}
