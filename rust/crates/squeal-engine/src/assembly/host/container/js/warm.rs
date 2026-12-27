//! The runner host that stays in the container between listings and runs, as
//! the one of a local project does (032-888). It speaks through `docker exec`
//! and ends with its input. The container, its target and its image are
//! compared before each question and again after each run, so an old host
//! never answers for a new container. A lost host costs nothing but time: the
//! same question goes to a host of its own, as it did before there was this one.
//! Runs are asked beside each other. One that was lost with the host of another
//! starts again in the same way.
use super::*;
use crate::assembly::host::container::kept::{beside_look, installed, same};
use live::Live;
use squeal_wire::{Call, Client, Method, runner::InvalidatedPath};
use std::time::Instant;

mod live;

/// So many losses without a finished run between them, and each question of
/// this project starts a host of its own from then on.
const LOSSES: u32 = 3;
/// For a host that was told to stop a run. The engine gives it ten seconds.
const GRACE: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(in crate::assembly::host::container) struct Warm {
    live: Option<Live>,
    losses: u32,
    starts: u32,
    told: bool,
}

/// One question to the host.
pub(in crate::assembly::host::container) struct Place<'a, 'env> {
    pub tree: &'a WorktreeEnv,
    pub runner: &'a mut ContainerRunner<'env>,
    pub dir: &'a Path,
    /// Where the last listing found the project.
    pub root: &'a str,
}

/// A run that the host was asked for.
pub(in crate::assembly::host::container) struct Asked {
    call: Call,
    mark: Mark,
    /// The container and the host that it goes on in.
    ready: Ready,
    host: u32,
    /// Cancelled: how long the host has for its answer.
    cut: Option<(Instant, [Call; 2])>,
}
impl Asked {
    fn overdue(&self) -> bool {
        self.call.deadline() <= Instant::now()
    }
}

pub(in crate::assembly::host::container) enum Turn {
    Asked(Box<Asked>),
    Report(Value),
    /// Lost with its host.
    Lost,
}

/// What the host listed, the container it is in, and the packages from before.
type Told = (HostStarted, Vec<Value>, Ready, Option<String>);

impl Warm {
    fn given_up(&self) -> bool {
        self.losses >= LOSSES
    }

    /// Why this project got slower, once.
    pub fn remark(&mut self, target: &Target) -> Option<String> {
        if !self.given_up() || std::mem::replace(&mut self.told, true) {
            return None;
        }
        let (name, at) = (&target.project["name"], &target.project["container"]);
        Some(format!(
            "The test runner of {} in container {} ended or did not answer {LOSSES} times in a row. \
             Squeal now starts a new one for each run there, which is slower.",
            name.as_str()?,
            at.as_str()?,
        ))
    }

    /// Whether the host that runs is one for this container and this install.
    fn keep_current(&mut self, place: &Place<'_, '_>, ready: &Ready, install: Option<&String>) {
        let current = self.live.as_ref().is_some_and(|live| {
            same(ready, &live.ready)
                && ready.program.is_some()
                && live.root == place.root
                && install.is_some()
                && live.install.as_ref() == install
                && live.client.lost().is_none()
        });
        if !current && let Some(live) = self.live.take() {
            // Its exec ends with its input. One that does not end goes with
            // the container, and holds nothing that the next one needs.
            let _ = live.client.close(GRACE);
        }
    }

    fn start(&mut self, target: &Target, place: &mut Place<'_, '_>) -> Result<(), ClientError> {
        let install = installed(place.tree.root(), place.root);
        self.starts += 1;
        let temp = place.dir.join("logs").join(format!("host-{}", self.starts));
        fs::create_dir(&temp)?;
        let mut words: Vec<String> = vec![
            "node".into(),
            "--disable-warning=ExperimentalWarning".into(),
            text(&target.cli.canonicalize()?)?.into(),
            "runner-host".into(),
            text(place.tree.root())?.into(),
            "--runner".into(),
            target.kind.as_str().into(),
        ];
        if target.nice > 0 {
            words.extend(["--nice".into(), target.nice.to_string()]);
        }
        let (command, ready) = place
            .runner
            .attach(&words, Some(&target.stop))
            .map_err(refused)?;
        let client = Client::start_as(
            command,
            target.kind,
            target.options(&temp, &place.dir.join("cache"))?,
            target.policy.clone(),
            Duration::from_millis(target.budget),
            &target.stop,
        )?;
        whole(place.tree, client.started())?;
        self.live = Some(Live {
            number: self.starts,
            client,
            ready,
            root: place.root.to_owned(),
            install,
            whole: true,
        });
        Ok(())
    }

    /// The host is gone, or it does not answer. Killing the Docker client ends
    /// nothing in the container, so that goes too.
    fn lose(&mut self, place: &mut Place<'_, '_>) -> io::Result<()> {
        self.live = None;
        self.losses += 1;
        place.runner.close().map_err(refused)
    }

    /// What the host lists now. `None` if it was lost.
    pub fn list(
        &mut self,
        target: &Target,
        place: &mut Place<'_, '_>,
        changes: &[InvalidatedPath],
    ) -> io::Result<Option<Told>> {
        if self.given_up() {
            return Ok(None);
        }
        let (ready, install) = beside_look(place.tree, place.root, || {
            let stop = Some(&*target.stop);
            place.runner.preflight_cancellable("node", stop)
        });
        let ready = ready.map_err(refused)?;
        self.keep_current(place, &ready, install.as_ref());
        match self.frames(target, place, changes) {
            Ok(frames) => {
                let live = self.live.as_ref().unwrap();
                let started = live.client.started().clone();
                Ok(Some((started, frames, ready, install)))
            }
            Err(e) => self.failed(target, place, e).map(|()| None),
        }
    }

    fn failed(
        &mut self,
        target: &Target,
        place: &mut Place<'_, '_>,
        error: ClientError,
    ) -> io::Result<()> {
        if target.stop.load(Ordering::Acquire) {
            self.live = None;
            return Err(io::Error::other("cancelled"));
        }
        match error {
            // An answer: this project cannot be listed or run.
            ClientError::Rejected(e) => {
                self.live = None;
                Err(io::Error::other(e.message.to_string_lossy()))
            }
            ClientError::Invalid(why) => {
                self.live = None;
                Err(io::Error::other(why))
            }
            ClientError::Lost { .. } | ClientError::Closed => self.lose(place),
        }
    }

    fn frames(
        &mut self,
        target: &Target,
        place: &mut Place<'_, '_>,
        changes: &[InvalidatedPath],
    ) -> Result<Vec<Value>, ClientError> {
        let budget = Duration::from_millis(target.budget);
        let stop = &target.stop;
        // A host that starts now reads every file as it is.
        let told = self.live.is_some() && !changes.is_empty();
        if self.live.is_none() {
            self.start(target, place)?;
        }
        let live = self.live.as_mut().unwrap();
        let mut ask = |method, args| {
            let call = live.client.request(method, args, budget)?;
            live.answer(&call, stop)
        };
        if told {
            let paths = changes.iter().map(InvalidatedPath::json).collect();
            ask(Method::Invalidate, vec![Value::Array(paths)])?;
        }
        let files = ask(Method::TestFiles, vec![])?;
        let mut frames = vec![files, ask(Method::Environment, vec![])?];
        let files = frames[0].as_array().cloned().unwrap_or_default();
        let calls = files
            .into_iter()
            .map(|file| live.client.request(Method::Closure, vec![file], budget))
            .collect::<Result<Vec<_>, _>>()?;
        for call in calls {
            frames.push(live.answer(&call, stop)?);
        }
        if !live.whole {
            return Err(ClientError::Invalid("container host omitted files".into()));
        }
        Ok(frames)
    }

    /// Starts a run in the container that was selected.
    pub fn ask(
        &mut self,
        target: &Target,
        place: &mut Place<'_, '_>,
        selected: &Ready,
        logs: &Path,
        job: &Job,
        stop: &AtomicBool,
    ) -> io::Result<Turn> {
        if self.given_up() {
            return Ok(Turn::Lost);
        }
        // The short check before a run on an open host ends sooner than a
        // new container starts.
        let stop = if self.live.is_some() {
            &target.stop
        } else {
            stop
        };
        let ready = match place.runner.still_selected("node", Some(stop)) {
            Ok(ready) => ready,
            Err(e) => return not_run(e, job).map(Turn::Report),
        };
        if job.cancel.load(Ordering::Acquire) {
            return Ok(Turn::Report(report::Report::default().finish()));
        }
        let install = installed(place.tree.root(), place.root);
        self.keep_current(place, &ready, install.as_ref());
        if self.live.is_none()
            && let Err(e) = self.start(target, place)
        {
            return self.failed(target, place, e).map(|()| Turn::Lost);
        }
        let live = self.live.as_mut().unwrap();
        if !same_node(selected, &ready.key, live.client.started())? {
            self.live = None;
            return Ok(Turn::Report(report::Report::rekey(
                &job.files,
                "container JS host changed".into(),
            )));
        }
        let mark = mark(place.tree.root(), target.kind.as_str(), &job.run_id);
        match live.run(logs, job, &mark) {
            Ok(call) => Ok(Turn::Asked(Box::new(Asked {
                call,
                mark,
                ready,
                host: live.number,
                cut: None,
            }))),
            Err(e) => self.failed(target, place, e).map(|()| Turn::Lost),
        }
    }

    /// What came of the run, if it ended.
    pub fn poll(
        &mut self,
        target: &Target,
        place: &mut Place<'_, '_>,
        asked: &mut Asked,
        job: &Job,
    ) -> io::Result<Option<Turn>> {
        let live = self.live.as_mut().filter(|l| l.number == asked.host);
        let Some(live) = live else {
            return self.gone(target, place, asked, job).map(Some);
        };
        let Some(said) = live.said(asked, target, job) else {
            return Ok(None);
        };
        // This host started the tests and stays. Any other end of a run takes
        // the container along.
        if matches!(
            said,
            Ok(_) | Err(ClientError::Rejected(_) | ClientError::Invalid(_))
        ) && let Err(e) = place.runner.end_left(&asked.mark, Some(&target.stop))
        {
            return not_run(e, job).map(|value| Some(Turn::Report(value)));
        }
        let value = match said {
            Ok(value) => own(value)?,
            Err(_) if job.cancel.load(Ordering::Acquire) => {
                self.live = None;
                place.runner.close().map_err(refused)?;
                return Ok(Some(Turn::Report(report::Report::default().finish())));
            }
            // One run without an answer ends the host for all of them.
            Err(ClientError::Lost {
                timed_out: true, ..
            }) if asked.overdue() => {
                self.lose(place)?;
                return Ok(Some(Turn::Report(report::Report::hung())));
            }
            Err(e) => {
                return self.failed(target, place, e).map(|()| Some(Turn::Lost));
            }
        };
        self.losses = 0;
        let after = match place.runner.still_selected("node", Some(&target.stop)) {
            Ok(after) => after,
            Err(e) => return not_run(e, job).map(|value| Some(Turn::Report(value))),
        };
        Ok(Some(Turn::Report(if same(&after, &asked.ready) {
            value
        } else {
            report::Report::rekey(&job.files, "the container changed during the run".into())
        })))
    }

    /// The host ended for another run or for a listing.
    fn gone(
        &mut self,
        target: &Target,
        place: &mut Place<'_, '_>,
        asked: &Asked,
        job: &Job,
    ) -> io::Result<Turn> {
        // What this run started can go on in the container without its host.
        if place.runner.holds(&asked.ready)
            && let Err(e) = place.runner.end_left(&asked.mark, Some(&target.stop))
        {
            return not_run(e, job).map(Turn::Report);
        }
        if job.cancel.load(Ordering::Acquire) {
            return Ok(Turn::Report(report::Report::default().finish()));
        }
        if asked.overdue() {
            return Ok(Turn::Report(report::Report::hung()));
        }
        Ok(Turn::Lost)
    }
}
