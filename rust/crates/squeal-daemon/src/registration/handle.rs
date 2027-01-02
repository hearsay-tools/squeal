mod mailbox;
mod observation;
#[cfg(test)]
#[path = "../../tests/registration/rests.rs"]
pub(super) mod rests;

use super::*;
use crate::bell::Bell;
pub(super) use observation::Counters;
pub use observation::Observation;
use projection::Projected;
use squeal_engine::{assembly::Status, keying::KeyedGit};
use squeal_store::repos::TestFileRef;
use std::{
    path::Path,
    sync::{
        OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender, TrySendError},
    },
};

#[derive(Debug)]
pub struct Snapshot<T = Status> {
    pub observation: Observation,
    pub detail: Option<T>,
}
/// Always fenced. Failure and leftover scratch are separate from that proof.
#[derive(Clone, Copy, Debug)]
pub struct Exit {
    pub failed: bool,
    pub cleanup_failed: bool,
}

pub(super) enum Response {
    Checkpoint(squeal_json::Value),
    Full(Snapshot),
    Remote(squeal_json::Value),
    Queued(usize),
    Evidence(io::Result<evidence::Evidence>),
    Projected(Projected),
}

pub(super) enum Command {
    Checkpoint(crate::socket::Checkpoint),
    Remote(squeal_json::Value),
    Status,
    Inspect,
    Groups(groups::Groups),
    Nudge,
    /// A tool may have changed a file, and the watch does not see all of them.
    Look,
    /// A hook saw this commit, and the owner has not looked at it (032-1376).
    Head(String),
    Evidence,
    /// Without `compare` the caller takes the publication as it is and ends
    /// with a full `Confirm` (032-549).
    /// `report` looks for a new commit too, as each Stop does.
    Fresh {
        compare: bool,
        report: bool,
    },
    /// `compare` as of `Fresh`, for the first read of a start (032-1018).
    Confirm {
        pin_idle: bool,
        compare: bool,
    },
    /// Are the results of these files current? As `Confirm`, but a first part
    /// answers too, for what it lists (032-715).
    Named(Vec<TestFileRef>),
    Refresh(bool),
    /// A status that names its files, at rest: it compares as a hook does, and
    /// what moved is refused (032-1264). `Refresh` wakes the hosts for that.
    Rest,
    /// The last question of a status that names its files. It is refused where a
    /// `Refresh` lists anew (032-1396).
    Last,
    Run(Vec<TestFileRef>, u32),
    Explicit(crate::socket::Explicit),
}
impl Command {
    /// A hook's bounded read, and its comparison before the answer leaves.
    pub fn hook(&self) -> bool {
        matches!(
            self,
            Self::Fresh { .. } | Self::Confirm { .. } | Self::Named(_) | Self::Rest
        )
    }
    /// A command waits for this answer, or for the reason why there is none.
    pub fn commanded(&self) -> bool {
        matches!(
            self,
            Self::Status
                | Self::Refresh(_)
                | Self::Last
                | Self::Run(..)
                | Self::Explicit(_)
                | Self::Checkpoint(_)
                | Self::Remote(_)
        )
    }
}
pub(super) struct Call {
    pub command: Command,
    pub asked: Instant,
    pub deadline: Instant,
    pub project: bool,
    /// Of a `Refresh` by a status that names its files: these alone can answer
    /// it, before the whole list is there (`drive/by_name.rs`).
    pub names: Vec<String>,
    /// It waits for the results of `names`.
    pub waits: bool,
    pub reply: SyncSender<io::Result<Response>>,
}
#[derive(Default)]
pub(super) struct Published {
    // Uninitialized, unborn, or a published SHA.
    head: Mutex<Option<Option<String>>>,
    changed: std::sync::Condvar,
    /// The last commit whose report a hook waited for in vain.
    #[cfg(feature = "daemon-allocator")]
    late: Mutex<Option<String>>,
    /// The last commit whose report a hook asked for.
    #[cfg(feature = "daemon-allocator")]
    asked: Mutex<Option<String>>,
}
impl Published {
    pub(super) fn publish(&self, head: &Option<String>) {
        *self.head.lock().unwrap() = Some(head.clone());
        self.changed.notify_all();
    }
    #[cfg(feature = "daemon-allocator")]
    fn has(&self, head: &String) -> bool {
        !Self::moved(&self.head.lock().unwrap(), head)
    }
    #[cfg(feature = "daemon-allocator")]
    fn moved(seen: &Option<Option<String>>, head: &String) -> bool {
        seen.as_ref().is_some_and(|s| s.as_ref() != Some(head))
    }
    /// Waits on publication outside the mailbox, never delaying peers.
    #[cfg(feature = "daemon-allocator")]
    fn reported(&self, head: &String, end: Instant) -> bool {
        let left = end.saturating_duration_since(Instant::now());
        let seen = self.head.lock().unwrap();
        let wait = (self.changed).wait_timeout_while(seen, left, |s| Self::moved(s, head));
        !Self::moved(&wait.unwrap().0, head)
    }
}
/// The longest wait of a hook for the report of a commit, as in stable.
#[cfg(feature = "daemon-allocator")]
const HEAD_MOVE_WAIT: Duration = Duration::from_millis(500);
/// Two comparisons of this time leave a hook none to tell its news, and one
/// can still end in time (032-549).
pub(crate) const SLOW: std::ops::Range<Duration> =
    Duration::from_millis(200)..Duration::from_millis(800);

/// Only the owner can prove that its sleep has no queued checks behind it.
/// Ask only under pressure: that proof visits the scheduler's inventory.
#[derive(Default)]
enum Rest {
    #[default]
    Awake,
    Sleeping,
    Asked(Instant),
    Offered,
    Taken,
}

struct Shared {
    tickets: Mutex<mailbox::Tickets>,
    rest: Mutex<Rest>,
    bell: Arc<Bell>,
    seen: Arc<Published>,
    /// Since when.
    stopped: OnceLock<Instant>,
    /// A command asked for a status before there was one.
    asked: AtomicBool,
    last: Mutex<Option<Observation>>,
    /// Since when the engine is in its step.
    step: Mutex<Option<Instant>>,
    /// `WorktreeEngine::keyed_git`.
    keyed_git: Mutex<Option<KeyedGit>>,
    /// How long a comparison with the disk takes, in ms: `mailbox::counted`.
    compared: AtomicU64,
    /// The system refuses a watch (032-916): a hook has to ask for a look.
    unwatched: AtomicBool,
    /// A hook asked for the listing the engine missed at rest (032-1092).
    after_rest: AtomicBool,
    /// The last tool or prompt hook ended in its final comparison.
    late: AtomicBool,
    /// Edits that no hook could judge yet: `Handle::edit`.
    edits: Mutex<std::collections::HashMap<String, i64>>,
    /// When a consumer last waited in vain to tell an UNKNOWN: `Handle::pause`.
    pauses: Mutex<std::collections::HashMap<String, Instant>>,
    /// Waits that an answer of the test pool ended.
    #[cfg(test)]
    answers: AtomicU64,
    /// Added to the age of each look, in ms.
    #[cfg(test)]
    older: AtomicU64,
    #[cfg(test)]
    pub(super) rests: rests::Rests,
}
impl Shared {
    fn stop(&self) {
        self.stopped.get_or_init(Instant::now);
        self.bell.ring();
    }
}
use mailbox::Mail;
pub(super) use mailbox::Mailbox;

enum Thread {
    Running(thread::JoinHandle<io::Result<Exit>>),
    Done(Result<Exit, io::ErrorKind>),
}
struct Endpoint {
    /// `Observation::at_ms` counts from here.
    origin: Instant,
    trace: Arc<trace::Trace>,
    settings: Settings,
    incarnation: String,
    temp: Arc<Temp>,
    shared: Arc<Shared>,
    tx: SyncSender<Mail>,
    thread: Mutex<Thread>,
}
impl Drop for Endpoint {
    fn drop(&mut self) {
        self.shared.stop();
    }
}
/// Never redirected to another registration. Keep one until retire returns Ok.
#[derive(Clone)]
pub struct Handle(Arc<Endpoint>);
impl Handle {
    pub(super) fn channel(
        temp: &Arc<Temp>,
        settings: &Settings,
        origin: Instant,
    ) -> io::Result<(Self, Mailbox)> {
        let (bell, sleeper) = Bell::new()?;
        let shared = Arc::new(Shared {
            bell,
            tickets: Default::default(),
            rest: Default::default(),
            seen: Default::default(),
            unwatched: AtomicBool::new(false),
            stopped: Default::default(),
            asked: Default::default(),
            last: Default::default(),
            step: Default::default(),
            keyed_git: Default::default(),
            compared: Default::default(),
            after_rest: Default::default(),
            late: Default::default(),
            edits: Default::default(),
            pauses: Default::default(),
            #[cfg(test)]
            answers: Default::default(),
            #[cfg(test)]
            older: Default::default(),
            #[cfg(test)]
            rests: Default::default(),
        });
        let trace = Arc::new(trace::Trace::new(origin));
        let (tx, mail) = Mailbox::new(shared.clone(), trace.clone(), sleeper);
        let handle = Self(Arc::new(Endpoint {
            origin,
            trace: trace.clone(),
            settings: settings.clone(),
            incarnation: temp.incarnation.clone(),
            temp: temp.clone(),
            shared: shared.clone(),
            tx,
            thread: Mutex::new(Thread::Done(Err(io::ErrorKind::NotConnected))),
        }));
        Ok((handle, mail))
    }
    pub(super) fn attach(self, join: thread::JoinHandle<io::Result<Exit>>) -> Self {
        *self.0.thread.lock().unwrap() = Thread::Running(join);
        self
    }
    /// Compare the actual registration, including the literal root and session environment.
    pub(crate) fn matches(&self, settings: &Settings) -> bool {
        self.0.shared.stopped.get().is_none() && self.0.settings == *settings
    }
    pub fn telemetry(&self) -> (squeal_json::Value, Vec<i64>) {
        self.0.trace.fields()
    }
    pub fn incarnation(&self) -> &str {
        &self.0.incarnation
    }
    pub fn temp(&self) -> &Path {
        &self.0.temp.path
    }
    /// Its engine takes no result any more (032-713).
    pub(crate) fn lost_temp(&self) -> bool {
        self.0.temp.deleted()
    }
    pub(crate) fn live(&self) -> io::Result<()> {
        if self.0.shared.stopped.get().is_some() {
            Err(io::ErrorKind::BrokenPipe.into())
        } else {
            Ok(())
        }
    }
    pub(crate) fn comparison(&self) -> Duration {
        Duration::from_millis(self.0.shared.compared.load(Ordering::Relaxed))
    }
    /// As if the last comparison had taken so long.
    #[cfg(all(test, feature = "daemon-allocator"))]
    pub(crate) fn compared_in(&self, ms: u64) {
        self.0.shared.compared.store(ms, Ordering::Relaxed);
    }
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn late(&self, late: bool) -> bool {
        self.0.shared.late.swap(late, Ordering::Relaxed)
    }
    /// The revision before the last edit of this consumer, while no hook has
    /// said or ruled out that no test reads it. Only a hook after an edit says
    /// that, and the engine may read the edit after that hook (032-577).
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn edit(&self, consumer: &str) -> Option<i64> {
        self.0.shared.edits.lock().unwrap().get(consumer).copied()
    }
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn set_edit(&self, consumer: String, before: Option<i64>) {
        let mut edits = self.0.shared.edits.lock().unwrap();
        match before {
            // Of sessions that ended meanwhile nothing is asked again.
            Some(_) if edits.len() >= 256 && !edits.contains_key(&consumer) => edits.clear(),
            None => drop(edits.remove(&consumer)),
            Some(_) => {}
        }
        if let Some(before) = before {
            edits.insert(consumer, before);
        }
    }
    /// Whether this consumer waited in vain a short time ago for a comparison
    /// that only an UNKNOWN needs (032-625). All other news asks anyway.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn paused(&self, consumer: &str) -> bool {
        const PAUSE: Duration = Duration::from_secs(30);
        let pauses = self.0.shared.pauses.lock().unwrap();
        pauses.get(consumer).is_some_and(|at| at.elapsed() < PAUSE)
    }
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn pause(&self, consumer: String) {
        let mut pauses = self.0.shared.pauses.lock().unwrap();
        if pauses.len() >= 256 && !pauses.contains_key(&consumer) {
            pauses.clear();
        }
        pauses.insert(consumer, Instant::now());
    }
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn unpause(&self, consumer: &str) {
        self.0.shared.pauses.lock().unwrap().remove(consumer);
    }
    pub fn last(&self) -> io::Result<Observation> {
        let mut last = *self.0.shared.last.lock().unwrap();
        let step = *self.0.shared.step.lock().unwrap();
        if let Some(last) = &mut last {
            last.stuck = step.is_some_and(|s| s.elapsed() >= Duration::from_secs(1));
        }
        self.live()?;
        last.ok_or_else(|| io::ErrorKind::WouldBlock.into())
    }
    /// 032-768: when the owner last looked, on a wall clock that shows `at`
    /// now. The wall clock jumps when a computer wakes from sleep, and the
    /// monotonic one stood still: only the look's age is taken from it.
    pub fn looked(&self, last: &Observation, at: i64) -> i64 {
        let now = self.0.origin.elapsed().as_millis() as u64;
        #[cfg(test)]
        let now = now + self.0.shared.older.load(Ordering::Relaxed);
        at.saturating_sub(now.saturating_sub(last.at_ms) as i64)
    }
    #[cfg(test)]
    pub(crate) fn look_older(&self, by: Duration) {
        self.0
            .shared
            .older
            .store(by.as_millis() as u64, Ordering::Relaxed);
    }
    /// Waits of the owner that an answer of the test pool ended.
    #[cfg(test)]
    pub(crate) fn answers(&self) -> u64 {
        self.0.shared.answers.load(Ordering::Relaxed)
    }
    #[cfg(test)]
    pub(crate) fn answered(&self) {
        self.0.tx.try_send(Mail::Answered).unwrap();
        self.0.shared.bell.knock();
    }
    /// Full internal history. Service requests must use the projected methods instead.
    pub fn status(&self, files: bool, deadline: Instant) -> io::Result<Snapshot> {
        if files {
            self.call(Command::Status, deadline)
        } else {
            self.compact(deadline)
        }
    }
    /// The writer acknowledgement wakes the tool. Only a tool observing
    /// a different HEAD waits. The owner's look goes on without it, and no
    /// other tool waits for the same commit again (032-1376).
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn sync_on_head_move(&self, deadline: Instant) {
        let end = deadline.min(Instant::now() + HEAD_MOVE_WAIT);
        let Ok(Some(head)) = squeal_presence::read_git_head(&self.0.settings.root) else {
            return;
        };
        let published = &self.0.shared.seen;
        let known = published.head.lock().unwrap().clone();
        if !Published::moved(&known, &head) {
            // Another branch at the same commit changes no file, but some keys
            // (032-1021), and so does `git config`. Their results come with a
            // later hook.
            let keyed = self.0.shared.keyed_git.lock().unwrap().clone();
            let root = &self.0.settings.root;
            if keyed.is_some_and(|keyed| !keyed.stands(root)) {
                let _ = self.ask(Command::Refresh(false), deadline, false);
            }
            return;
        }
        // 032-742: a switch changes files, so its report comes after a new
        // listing and with a later hook. Only a commit is worth the wait.
        let root = &self.0.settings.root;
        let switched = matches!(&known, Some(Some(known))
            if squeal_presence::only_switched(root, known, &head));
        // The owner can be in a long step.
        let by = Instant::now() + Duration::from_secs(30);
        let asked = self.ask(Command::Head(head.clone()), by, false);
        if asked.is_err() || switched {
            return;
        }
        *published.asked.lock().unwrap() = Some(head.clone());
        if published.late.lock().unwrap().as_ref() == Some(&head) {
            return;
        }
        if !published.reported(&head, end) {
            *published.late.lock().unwrap() = Some(head);
        }
    }
    /// A turn ends or begins. What a commit broke is known with its report at
    /// the earliest, so one that a tool has asked for is waited for once more,
    /// and then the runs that it started. No tool waits for it any longer, and
    /// the turn would end without a word of them. Nothing where none is owed.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn sync_at_turn(&self, deadline: Instant) {
        let published = &self.0.shared.seen;
        let Some(head) = published.asked.lock().unwrap().clone() else {
            return;
        };
        let end = deadline.min(Instant::now() + HEAD_MOVE_WAIT);
        if published.has(&head) || Instant::now() >= end {
            return;
        }
        // Another commit has an asker of its own.
        let now = squeal_presence::read_git_head(&self.0.settings.root);
        if !now.is_ok_and(|now| now.as_ref() == Some(&head)) {
            return;
        }
        #[cfg(test)]
        let end = {
            super::TURN_WAITED.set(Some(false));
            let longer = super::AT_TURN.take().map(|at| at());
            longer.map_or(end, |wait| deadline.min(Instant::now() + wait))
        };
        let by = Instant::now() + Duration::from_secs(30);
        if self.ask(Command::Head(head.clone()), by, false).is_err()
            || !published.reported(&head, end)
        {
            return;
        }
        // The owner answers after the step that followed the report.
        let _ = self.status(true, end);
        while Instant::now() < end && self.last().is_ok_and(|o| o.running || !o.ready) {
            std::thread::sleep(Duration::from_millis(5));
        }
        #[cfg(test)]
        super::TURN_WAITED.set(Some(Instant::now() < end));
    }
    /// Even a hook answered from the store alone is a use of this worktree.
    /// Never wait for a mailbox slot or a reply. Stop can follow this look.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn look_if_missed(&self) -> bool {
        let shared = &self.0.shared;
        let last = shared.last.lock().unwrap();
        if last.is_some_and(|o| o.quiet && o.missed)
            && !shared.after_rest.swap(true, Ordering::AcqRel)
        {
            shared.bell.ring();
        }
        shared.after_rest.load(Ordering::Acquire)
    }
    /// The hook of a tool or a prompt. Where the watch sees each edit this
    /// does nothing. It never waits: the results come with a later hook.
    pub(crate) fn look_for_edits(&self) {
        if self.0.shared.unwatched.load(Ordering::Relaxed) {
            let end = Instant::now() + Duration::from_secs(2);
            let _ = self.ask(Command::Look, end, false);
        }
    }
    pub fn refresh(&self, files: bool, deadline: Instant) -> io::Result<Snapshot> {
        self.call(Command::Refresh(files), deadline)
    }
    fn compact<T>(&self, deadline: Instant) -> io::Result<Snapshot<T>> {
        remaining(deadline)?;
        let last = self.last();
        if last.is_err() {
            self.0.shared.asked.store(true, Ordering::Release);
        }
        Ok(Snapshot {
            observation: last?,
            detail: None,
        })
    }
    pub fn projected_status(&self, files: bool, deadline: Instant) -> io::Result<Projected> {
        if files {
            self.project(Command::Status, deadline)
        } else {
            self.compact(deadline)
        }
    }
    pub fn projected_refresh(&self, files: bool, deadline: Instant) -> io::Result<Projected> {
        self.project(Command::Refresh(files), deadline)
    }
    /// `projected_refresh` for a status that names these files, and `waits` for them.
    pub(crate) fn look_at(
        &self,
        names: Vec<String>,
        waits: bool,
        deadline: Instant,
    ) -> io::Result<Projected> {
        self.look_by(Command::Refresh(false), (names, waits), deadline)
    }
    pub(crate) fn last_look(&self, names: Vec<String>, deadline: Instant) -> io::Result<Projected> {
        self.look_by(Command::Last, (names, false), deadline)
    }
    fn look_by(
        &self,
        command: Command,
        names: (Vec<String>, bool),
        deadline: Instant,
    ) -> io::Result<Projected> {
        let reply = crate::took::part(crate::took::Part::Engine, || {
            self.exchange(command, deadline, true, names)
        })?;
        let Response::Projected(snapshot) = reply else {
            unreachable!()
        };
        Ok(snapshot)
    }
    pub(crate) fn page(
        &self,
        revision: i64,
        offset: u32,
        rest: Option<i64>,
        deadline: Instant,
    ) -> io::Result<Projected> {
        let page = crate::socket::Explicit::Page {
            revision,
            offset,
            rest,
        };
        self.project(Command::Explicit(page), deadline)
    }
    pub(crate) fn rest(&self, deadline: Instant) -> io::Result<Projected> {
        self.project(Command::Rest, deadline)
    }
    pub(crate) fn explicit(
        &self,
        action: crate::socket::Explicit,
        deadline: Instant,
    ) -> io::Result<squeal_json::Value> {
        use crate::socket::Explicit;
        if matches!(action, Explicit::Reserve(_) | Explicit::Claim(_)) {
            remaining(deadline)?;
            self.live()?;
            let mut tickets = self.0.shared.tickets.lock().unwrap();
            if let Explicit::Claim(id) = action {
                return Ok(tickets.claim(&id));
            }
            let Explicit::Reserve(run) = action else {
                unreachable!()
            };
            if self.last().is_ok_and(|o| o.ready && !o.quiet) || tickets.remote {
                return Ok(squeal_json::object! {});
            }
            let reply = tickets.reserve(run)?;
            self.0.shared.bell.knock();
            return Ok(reply);
        }
        match self.send(Command::Explicit(action), deadline, false)? {
            Response::Full(_) => Ok(squeal_json::object! {}),
            Response::Checkpoint(row) => Ok(row),
            _ => Err(io::ErrorKind::InvalidData.into()),
        }
    }
    pub fn request(
        &self,
        files: Vec<TestFileRef>,
        promote_ms: u32,
        deadline: Instant,
    ) -> io::Result<()> {
        if !crate::socket::selection::valid(&files, promote_ms) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        self.call(Command::Run(files, promote_ms), deadline)
            .map(drop)
    }
    fn call(&self, command: Command, deadline: Instant) -> io::Result<Snapshot> {
        let Response::Full(snapshot) = self.send(command, deadline, false)? else {
            unreachable!()
        };
        Ok(snapshot)
    }
    fn project(&self, command: Command, deadline: Instant) -> io::Result<Projected> {
        let Response::Projected(snapshot) = self.send(command, deadline, true)? else {
            unreachable!()
        };
        Ok(snapshot)
    }
    /// The owner does what is asked also when nobody waits for the reply.
    pub(super) fn ask(
        &self,
        command: Command,
        deadline: Instant,
        project: bool,
    ) -> io::Result<Receiver<io::Result<Response>>> {
        self.ask_for(command, deadline, project, Default::default())
    }
    fn ask_for(
        &self,
        command: Command,
        deadline: Instant,
        project: bool,
        (names, waits): (Vec<String>, bool),
    ) -> io::Result<Receiver<io::Result<Response>>> {
        self.live()?;
        remaining(deadline)?;
        let (reply, rx) = mpsc::sync_channel(1);
        self.0
            .tx
            .try_send(Mail::Call(Call {
                project,
                names,
                waits,
                command,
                asked: Instant::now(),
                deadline,
                reply,
            }))
            .map_err(|e| match e {
                TrySendError::Full(_) => io::ErrorKind::WouldBlock,
                TrySendError::Disconnected(_) => io::ErrorKind::BrokenPipe,
            })?;
        self.0.shared.bell.knock();
        Ok(rx)
    }
    pub(super) fn send(
        &self,
        command: Command,
        deadline: Instant,
        project: bool,
    ) -> io::Result<Response> {
        crate::took::part(crate::took::Part::Engine, || {
            self.exchange(command, deadline, project, Default::default())
        })
    }
    fn exchange(
        &self,
        command: Command,
        deadline: Instant,
        project: bool,
        (names, waits): (Vec<String>, bool),
    ) -> io::Result<Response> {
        #[cfg(test)]
        let fresh = matches!(command, Command::Fresh { .. } | Command::Confirm { .. });
        #[cfg(test)]
        let groups = matches!(command, Command::Groups(_));
        #[cfg(test)]
        if groups && let Some(before) = BEFORE_GROUPS.take() {
            before();
        }
        struct Said(Instant, &'static str);
        impl Drop for Said {
            fn drop(&mut self) {
                squeal_wire::probe::since(self.0, format_args!("ask.{}", self.1));
            }
        }
        let _said = Said(
            Instant::now(),
            match &command {
                Command::Fresh { compare: true, .. } => "Fresh-compare",
                Command::Fresh { .. } => "Fresh",
                Command::Confirm { compare: true, .. } => "Confirm-compare",
                Command::Confirm { .. } => "Confirm",
                Command::Named(_) => "Named",
                Command::Evidence => "Evidence",
                Command::Refresh(_) => "Refresh",
                Command::Rest => "Rest",
                Command::Last => "Last",
                _ => "other",
            },
        );
        let deadline = deadline.min(Instant::now() + Duration::from_secs(120));
        let rx = self.ask_for(command, deadline, project, (names, waits))?;
        #[cfg(test)]
        if groups && let Some(after) = AFTER_GROUPS_SENT.take() {
            after();
        }
        #[cfg(test)]
        if fresh && let Some(after) = AFTER_FRESH_SENT.take() {
            after();
        }
        loop {
            self.live()?;
            match rx.recv_timeout(remaining(deadline)?.min(Duration::from_millis(25))) {
                Ok(result) => {
                    self.live()?;
                    remaining(deadline)?;
                    return result;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(io::ErrorKind::BrokenPipe.into());
                }
                Err(mpsc::RecvTimeoutError::Timeout) => (),
            }
        }
    }
    pub fn stop(&self) {
        self.0.shared.stop();
    }
    /// Called under the registry lock. None: not resting. False: ask again
    /// after the owner's next step. True: the owner cannot take another step.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn take_rest(&self) -> Option<bool> {
        let mut state = self.0.shared.rest.lock().unwrap();
        match *state {
            Rest::Sleeping => {
                *state = Rest::Asked(Instant::now());
                self.0.shared.bell.ring();
                Some(false)
            }
            // The owner may have picked up real work since the ring.
            Rest::Asked(at) if at.elapsed() < Duration::from_millis(25) => Some(false),
            Rest::Offered => {
                *state = Rest::Taken;
                Some(true)
            }
            _ => None,
        }
    }
    pub fn finished(&self) -> bool {
        match &*self.0.thread.lock().unwrap() {
            Thread::Running(t) => t.is_finished(),
            Thread::Done(_) => true,
        }
    }
    /// Timeout does not cancel retirement or authorize replacement. Safe to repeat.
    pub fn retire(&self, deadline: Instant) -> io::Result<Exit> {
        self.stop();
        let deadline = deadline.min(Instant::now() + Duration::from_secs(120));
        while !self.finished() {
            thread::sleep(remaining(deadline)?.min(Duration::from_millis(2)));
        }
        let mut state = self.0.thread.lock().unwrap();
        if let Thread::Done(exit) = &*state {
            return exit.map_err(Into::into);
        }
        let Thread::Running(join) =
            std::mem::replace(&mut *state, Thread::Done(Err(io::ErrorKind::Other)))
        else {
            unreachable!()
        };
        let result = join
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("registration thread failed")));
        *state = Thread::Done(result.as_ref().copied().map_err(io::Error::kind));
        result
    }
}
fn remaining(deadline: Instant) -> io::Result<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|d| !d.is_zero())
        .ok_or_else(|| io::ErrorKind::TimedOut.into())
}
