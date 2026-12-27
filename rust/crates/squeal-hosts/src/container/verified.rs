//! A container that passed every check answers one question before the next
//! command: is it the same start of the same container, does its target still
//! name the same image, and does the host still have the worktree that it
//! mounts? Anything else, and any doubt, is checked in full again (032-888).
//! What can change inside while it runs is asked anew each time, of a shell that
//! stays open there. Without one, a command of its own asks.
use super::{
    Batch, ContainerRunner, ImageInfo, Ready, Refusal, State,
    beside::Spare,
    consent::Target,
    docker::Session,
    guarded,
    key::Contents,
    preflight::node,
    shell::{Shell, quoted},
};
use squeal_json::{Value, parse};
use std::{sync::atomic::AtomicBool, time::Duration};

pub(super) struct Verified {
    /// When this container started. A restart keeps its ID.
    started: String,
    /// The mounted worktree.
    root: String,
    command: String,
    ready: Ready,
    /// Of this start: a look after its first answer found the same one.
    pub shell: Option<Shell>,
    pub spare: Spare,
}

/// For what takes 3 ms. Then it costs less to ask with a command of its own.
const ANSWER: Duration = Duration::from_secs(1);
/// For a short command of a project, as the start of its Python.
const COMMAND: Duration = Duration::from_secs(3);

/// The shells since the last answer that gave none, in containers of one image.
#[derive(Clone, Default)]
pub(super) struct Lost {
    image: String,
    count: u32,
}
impl Lost {
    fn note(&mut self, image: &str, answered: bool) {
        if answered || self.image != image {
            self.count = 0;
        }
        if !answered {
            image.clone_into(&mut self.image);
            self.count += 1;
        }
    }
    /// After three, containers of this image get no other.
    fn given_up(&self, image: &str) -> bool {
        self.image == image && self.count >= 3
    }
}

/// How much of a verified container is looked at again.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Look {
    /// All, also whether the target still names its image.
    Full,
    /// Not that, if the open shell answers: it tells the same start, its
    /// packages and its Node. For the time around a run or a listing, which a
    /// full look follows before its result counts.
    Inside,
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

    pub(super) fn open_shell(&self, id: &str) -> Option<Shell> {
        let workdir = format!("--workdir={}", self.target.workdir);
        let args = guarded("exec", &["--interactive", &workdir], &[id, "sh"]).ok()?;
        self.authorize().ok()?;
        Shell::new(self.host.cli.open(self.host.env, args).ok()?)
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
    /// The container that was selected, if a later question to its open shell
    /// can tell whether it still is the same.
    pub fn selected(&self, command: &str) -> Option<Ready> {
        let v = self.verified.as_ref()?;
        let (_, ready) = self.selected.as_ref()?;
        let same = v.command == command && v.shell.is_some() && v.ready.id == ready.id;
        same.then(|| ready.clone())
    }

    /// What a short command prints in the selected container, over its open
    /// shell. The look at the container goes on beside it: nothing is said of
    /// one that moved. No answer without a shell either, or if the command
    /// failed or took long: it changed nothing, and `run_batch` can run it.
    pub fn ask(
        &mut self,
        batch: &Batch,
        cancel: Option<&AtomicBool>,
    ) -> Result<Option<(Ready, String)>, Refusal> {
        self.answer(batch, cancel, Look::Full, COMMAND)
    }

    /// The same for a command that can take as long as its batch says.
    pub fn ask_long(
        &mut self,
        batch: &Batch,
        cancel: Option<&AtomicBool>,
    ) -> Result<Option<(Ready, String)>, Refusal> {
        let limit = Duration::from_millis(batch.timeout_ms);
        self.answer(batch, cancel, Look::Full, limit)
    }

    /// The same right after a preflight, which looked at the container.
    pub fn ask_next(
        &mut self,
        batch: &Batch,
        cancel: Option<&AtomicBool>,
    ) -> Result<Option<String>, Refusal> {
        let limit = Duration::from_millis(batch.timeout_ms);
        let answer = self.answer(batch, cancel, Look::Inside, limit)?;
        Ok(answer.map(|(_, said)| said))
    }

    fn answer(
        &mut self,
        batch: &Batch,
        cancel: Option<&AtomicBool>,
        look: Look,
        limit: Duration,
    ) -> Result<Option<(Ready, String)>, Refusal> {
        let (target, ready) = self.unmoved(&batch.command, cancel, Look::Inside)?;
        let Some(shell) = self.verified.as_mut().and_then(|v| v.shell.take()) else {
            return Ok(None);
        };
        let mut v = self.verified.take().unwrap();
        let session = Session {
            host: self,
            target: &target,
            cancel,
        };
        let mut words = vec![];
        for (k, v) in &batch.slots {
            words.push(format!("{k}={}", quoted(v)));
        }
        for word in session.words(batch)? {
            words.push(quoted(&word));
        }
        let (image, answer) = shell.ask(&words.join(" "), "", limit, cancel, || {
            (look == Look::Full).then(|| session.unmoved(&v))
        });
        self.lost.note(&ready.image.id, answer.is_some());
        if let Some(image) = image
            && unless_cancelled(image)?.is_none()
        {
            return Ok(None);
        }
        let said = answer.map(|(shell, said)| {
            v.shell = Some(shell);
            (ready, said)
        });
        self.verified = Some(v);
        Ok(said)
    }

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
            shell: None,
            spare: Spare::default(),
        });
    }

    /// The container that passed every check for this command and is still as
    /// it was then, with the key of this moment.
    pub(super) fn still_verified(
        &mut self,
        target: &Target,
        command: &str,
        cancel: Option<&AtomicBool>,
        look: Look,
    ) -> Result<Option<Ready>, Refusal> {
        let Some(mut v) = self.verified.take() else {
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
        let mut lost = self.lost.clone();
        let ready = unless_cancelled(session.again(&mut v, &mut lost, look));
        self.lost = lost;
        let ready = ready?;
        self.verified = ready.is_some().then_some(v);
        Ok(ready)
    }
}

impl Session<'_, '_> {
    /// The image of the container's target, if this start of it still runs.
    fn unmoved(&self, v: &Verified) -> Result<Option<ImageInfo>, Refusal> {
        let Some((started, image)) = self.look(&v.ready.id)? else {
            return Ok(None);
        };
        let image = self.image_info(&image)?;
        Ok((started == v.started && image.id == v.ready.image.id).then_some(image))
    }

    fn again(
        &self,
        v: &mut Verified,
        lost: &mut Lost,
        look: Look,
    ) -> Result<Option<Ready>, Refusal> {
        let (id, command) = (v.ready.id.clone(), v.command.clone());
        let mut script = self.contents_script(&command);
        if script.is_empty() {
            script.push(':');
        }
        let mut contents = None;
        let mut seen = None;
        if let Some(shell) = v.shell.take() {
            self.authorize()?;
            let (image, answer) = shell.ask(&script, &command, ANSWER, self.cancel, || {
                (look == Look::Full).then(|| self.unmoved(v))
            });
            seen = match image {
                Some(image) => Some(image?),
                None => answer.is_some().then(|| Some(v.ready.image.clone())),
            };
            contents = self.keep(v, lost, &command, answer);
        } else if !lost.given_up(&v.ready.image.id) {
            // Its first answer comes before the look that tells its start.
            let answer = self
                .open_shell(&id)
                .and_then(|shell| shell.ask(&script, &command, ANSWER, self.cancel, || ()).1);
            contents = self.keep(v, lost, &command, answer);
        }
        let seen = match seen {
            Some(seen) => seen,
            None => self.unmoved(v)?,
        };
        let Some(image) = seen else {
            return Ok(None);
        };
        let contents = match contents {
            Some(contents) => contents,
            None => self.contents(&id, &command)?,
        };
        let key = self.key(&image, &contents)?;
        self.authorize()?;
        Ok(Some(Ready {
            key,
            image,
            program: contents.program,
            ..v.ready.clone()
        }))
    }

    fn keep(
        &self,
        v: &mut Verified,
        lost: &mut Lost,
        command: &str,
        answer: Option<(Shell, String)>,
    ) -> Option<Contents> {
        lost.note(&v.ready.image.id, answer.is_some());
        let (shell, said) = answer?;
        v.shell = Some(shell);
        Some(self.contents_said(&said, command))
    }
}
