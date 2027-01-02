//! Only the owning checkpoint dispatches and receives run attribution. A
//! covered fast lane has an independent durable lifetime, not a second queue.
mod owed;
mod slot;
mod store;
#[cfg(test)]
#[path = "../../../tests/registration/checkpoint.rs"]
mod tests;
mod warmup;
use super::{Call, Command, Explicit, Owner, Response, WorktreeEngine, epoch};
use crate::journal::queue::{Request, Step};
use squeal_engine::{
    assembly::{FileDetailView, FileView, FolderWait},
    outcomes::{Decision, Outcome},
};
use squeal_policy::LoadedPolicy;
use squeal_scheduler::Phase;
use squeal_store::repos::TestFileRef;
use std::{
    collections::HashMap,
    io,
    sync::{Arc, mpsc::SyncSender},
    time::{Duration, Instant},
};

type Reply = SyncSender<io::Result<Response>>;

const MAX_CHILDREN: usize = 64;

#[derive(Default)]
pub(super) struct Tracker {
    debt: Option<owed::Debt>,
    owner: Slot,
    children: Vec<Slot>,
}

#[derive(Default)]
enum Slot {
    #[default]
    Idle,
    Opening(Active, Request<()>, Option<Reply>),
    Running(Active),
    // A completion can be refused: its transaction rechecks the revision.
    Closing(Active, Request<bool>),
}

pub(super) struct Active {
    id: String,
    joined: Vec<String>,
    // The last published revision that held the whole selection, and its
    // withdrawals. The stored row keeps the requested one until completion.
    revision: i64,
    withdrawals: i64,
    // The revision of the selection: no earlier run can be credited.
    since: i64,
    // Of the inventory that `selected` was last held against. A resume has to
    // prove the two equal to what the daemon before it stored (`owed`).
    policy: Arc<LoadedPolicy>,
    fast: bool,
    // A resumed request has no kind of its own; never issue its old ID as a new receipt.
    force: Option<bool>,
    warmup: Option<warmup::Reads>,
    queue: Vec<TestFileRef>,
    selected: HashMap<TestFileRef, Input>,
    dirty: bool,
    // Those still to reach the scheduler, at the inventory that `check` saw.
    asks: Vec<TestFileRef>,
    // All have a result, some at the key of another worktree's walk.
    confirms: bool,
    /// For folders that somebody writes in (032-1394), and when to look again:
    /// no publication tells that it goes on.
    folders: FolderWait,
    look_at: Option<Instant>,
}

/// The pause between two such looks.
const FOLDERS: Duration = Duration::from_millis(250);

/// What the published inventory says about a selection.
enum Check {
    /// A listing, a keying or a write is pending: neither complete nor abandon.
    Unpublished,
    /// Results are still owed.
    Held,
    End(&'static str),
}

struct Input {
    key: String,
    requested: bool,
    strict: bool,
    // It rested when it was selected (032-585), so it has no result and gets no
    // run from here, unless its key moves.
    unknown: bool,
    // Only the journal's own accepted run can satisfy --force.
    run: Option<String>,
    // Requested at this key. One that then has no result and no run gets none.
    asked: bool,
    // Asked before, at another key.
    again: bool,
    // The run whose outcome was known when it was selected.
    prior: Option<String>,
}

impl Input {
    fn new(f: &FileView<'_>, strict: bool) -> Self {
        Self {
            key: f.key.to_owned(),
            requested: false,
            strict,
            unknown: false,
            run: None,
            asked: false,
            again: false,
            prior: f.known.map(|k| k.run.run_id.clone()),
        }
    }
}

fn current(f: &FileView<'_>) -> bool {
    f.current
        && f.known.is_some_and(|k| {
            !k.states.is_empty() && k.states.iter().all(|s| s.outcome != Outcome::Unknown)
        })
}

/// A run since then failed, no result of it is saved (032-1318), and nothing has
/// changed since. That answers whoever waits. The runs after it only look whether it can be saved (032-1333).
fn told(f: &FileView<'_>, input: &Input) -> bool {
    f.known
        .is_some_and(|k| k.stands(f.key) && input.prior.as_ref() != Some(&k.run.run_id))
}

/// Its key could be saved, yet it has none: the index awaits a keying.
fn stale(row: &FileDetailView<'_>) -> bool {
    !row.keyed && row.saving.keeps_key()
}

impl Active {
    fn receipt(&self) -> Response {
        let unknown = self.selected.iter().filter(|(_, input)| input.unknown);
        Response::Checkpoint(squeal_json::object! {
            "id"=>&self.id, "revision"=>self.revision, "total"=>self.selected.len() as i64,
            "queued"=>self.queue.len() as i64,
            "unknown"=>unknown.map(|(file, _)| file.json()).collect::<Vec<_>>()
        })
    }

    /// Only right after `check` answered `Held` for this same inventory.
    fn dispatch(&mut self, e: &mut WorktreeEngine) -> io::Result<()> {
        if self.asks.is_empty() {
            return Ok(());
        }
        self.dirty = true;
        let asks = std::mem::take(&mut self.asks);
        let kind = |file: &TestFileRef| (self.selected[file].strict, self.selected[file].again);
        for group in asks.chunk_by(|a, b| kind(a) == kind(b)) {
            for chunk in group.chunks(1024) {
                let (strict, again) = kind(&chunk[0]);
                if again {
                    e.request_again(chunk, strict)?;
                } else if strict {
                    e.request_live_forced(chunk)?;
                } else {
                    e.request_backlog(chunk)?;
                }
            }
        }
        Ok(())
    }

    /// It follows the worktree until each listed file of its lane has a result
    /// at the key it has now (032-735). A file whose key moved, by an edit or by
    /// what its own run read, counts with the new one; a new file counts too.
    fn check(&mut self, e: &WorktreeEngine) -> Check {
        let view = e.status_view();
        let c = view.control();
        if c.awaiting_install || c.conflict || c.problem.is_some() {
            return Check::End("abandoned");
        }
        // A result counts at a key that was made here (032-1082).
        if self.confirms && !self.dirty {
            if self.selected.keys().any(|f| e.has_unconfirmed(f)) {
                return Check::Unpublished;
            }
            self.dirty = true;
        }
        self.dirty |= (self.look_at).is_some_and(|at| Instant::now() >= at);
        if !self.dirty
            || !c.ready
            || c.quiet
            || c.settling
            || e.tentative_inventory()
            || view.omitted().is_none()
        {
            return Check::Unpublished;
        }
        let rows: Vec<_> = view.file_details().collect();
        if rows.iter().any(stale) {
            return Check::Unpublished;
        }
        self.policy = view.policy();
        let forced = self.forced();
        let mut before = std::mem::take(&mut self.selected);
        let (mut owed, mut unproved, mut unknown) = (false, false, false);
        let mut folders = vec![];
        for row in &rows {
            if self.fast && !row.owner.is_some_and(|g| g.name == "tests") {
                continue;
            }
            let f = &row.file;
            let file = TestFileRef::new(f.project, f.path);
            let input = before.remove(&file);
            let mut input = input.unwrap_or_else(|| Input::new(f, forced));
            let ran = f.known.map(|k| &k.run.run_id);
            if input.key != f.key {
                input.key = f.key.to_owned();
                input.again |= input.asked;
                (input.unknown, input.asked) = (false, false);
                // A run that itself moved the key is still the one that counts.
                input.run = input.run.filter(|run| current(f) && Some(run) == ran);
            }
            let answered = self.warmup.is_none() && told(f, &input);
            let rests = input.unknown || (f.rests && (!input.strict || input.again));
            if !answered && rests && f.awaits_folder.is_some() {
                folders.extend(f.awaits_folder);
            } else if answered || rests {
                unknown = true;
            } else if !current(f) || (input.strict && input.run.as_ref() != ran) {
                if !input.asked {
                    input.asked = true;
                    if !std::mem::replace(&mut input.requested, true) {
                        self.queue.push(file.clone());
                    }
                    self.asks.push(file.clone());
                    owed = true;
                } else if f.looks_again
                    || matches!(f.phase, Some(Phase::Queued | Phase::Running(_)))
                {
                    owed = true;
                } else if f.awaits_folder.is_some() {
                    folders.extend(f.awaits_folder);
                } else {
                    unproved = true;
                }
            }
            self.selected.insert(file, input);
        }
        self.queue.retain(|file| self.selected.contains_key(file));
        self.dirty = false;
        let waits = !folders.is_empty();
        let holds = (self.folders).holds(owed || unproved, folders.into_iter());
        self.look_at = holds.then(|| Instant::now() + FOLDERS);
        (owed, unknown) = (owed || holds, unknown || waits && !holds);
        if unproved {
            return Check::End("abandoned");
        }
        self.revision = c.revision;
        self.withdrawals = view.withdrawals() as i64;
        self.confirms = !owed && self.selected.keys().any(|f| e.has_unconfirmed(f));
        if owed {
            Check::Held
        } else if self.confirms {
            Check::Unpublished
        } else if c.failed_runners > 0 || unknown {
            // 003-52: the healthy files are done. A failed runner's are in no selection.
            // 032-585: nor is a suite complete with a file that rests.
            Check::End("abandoned")
        } else {
            Check::End("completed")
        }
    }

    fn forced(&self) -> bool {
        self.force == Some(true) || self.selected.values().any(|input| input.strict)
    }
}

impl Tracker {
    pub fn busy(&self) -> bool {
        self.debt.is_some() || self.owner.busy() || self.children.iter().any(Slot::busy)
    }
    pub fn opening(&self) -> bool {
        self.owner.opening()
    }
    pub fn recheck(&mut self) {
        self.owner.recheck();
        for child in &mut self.children {
            child.recheck();
        }
    }
    /// Whether it was admitted.
    pub fn start(&mut self, owner: &Owner, e: &WorktreeEngine, call: Call) -> bool {
        let reply = Some(call.reply.clone());
        let reply = match self.admit(owner, e, &call.command, reply) {
            Ok(None) => return true, // the opening write now owns the reply
            Ok(Some(receipt)) => Ok(receipt),
            Err(error) => Err(error),
        };
        let admitted = reply.is_ok();
        let _ = call.reply.try_send(reply);
        admitted
    }
    /// As `start`, for a request whose client has gone. False: not now.
    pub fn start_kept(
        &mut self,
        owner: &Owner,
        e: &WorktreeEngine,
        fast: bool,
        force: bool,
    ) -> io::Result<bool> {
        let view = e.status_view();
        let asked = Command::Explicit(Explicit::Checkpoint {
            revision: view.control().revision,
            withdrawals: view.withdrawals() as i64,
            fast,
            force,
        });
        match self.admit(owner, e, &asked, None) {
            Ok(_) => Ok(true),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::InvalidInput
                ) =>
            {
                Ok(false)
            }
            Err(e) => Err(e),
        }
    }
    fn admit(
        &mut self,
        owner: &Owner,
        e: &WorktreeEngine,
        asked: &Command,
        reply: Option<Reply>,
    ) -> io::Result<Option<Response>> {
        let view = e.status_view();
        let (revision, withdrawals, fast, force, warm) = match *asked {
            Command::Explicit(Explicit::Checkpoint {
                revision,
                withdrawals,
                fast,
                force,
            }) => (revision, withdrawals, fast, force, false),
            // No client-side selection. This request owns every file of
            // the whole inventory that this turn sees at the given revision.
            Command::Explicit(Explicit::Warmup(revision)) => {
                (revision, view.withdrawals() as i64, false, true, true)
            }
            _ => unreachable!(),
        };
        let c = view.control();
        if !owner.pool.scratch.is_live()
            || c.revision != revision
            || view.withdrawals() as i64 != withdrawals
            || c.conflict
            || c.quiet
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if !(c.awaiting_install && !warm)
            && (!c.ready || e.tentative_inventory() || view.omitted().is_none())
        {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let mut covering = None;
        for slot in std::iter::once(&self.owner).chain(&self.children) {
            if let Slot::Running(active) = slot
                && !warm
                && active.warmup.is_none()
                && active.revision == revision
                && active.withdrawals == withdrawals
            {
                if active.fast == fast
                    && active.force == Some(force)
                    && (!force || active.selected.values().all(|i| i.run.is_none()))
                {
                    return Ok(Some(active.receipt()));
                }
                if fast && !active.fast && self.children.len() < MAX_CHILDREN {
                    covering = Some(active);
                }
            }
        }
        if covering.is_none() && (self.busy() || (force && c.running)) {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let mut active = Active {
            id: store::uuid()?,
            joined: vec![],
            revision,
            withdrawals,
            since: revision,
            policy: view.policy(),
            fast,
            force: Some(force),
            warmup: warm.then(warmup::Reads::default),
            queue: vec![],
            selected: HashMap::new(),
            dirty: true,
            asks: vec![],
            confirms: false,
            folders: FolderWait::default(),
            look_at: None,
        };
        for row in view.file_details().take_while(|_| !c.awaiting_install) {
            if fast && !row.owner.is_some_and(|g| g.name == "tests") {
                continue;
            }
            let f = row.file;
            let file = TestFileRef::new(f.project, f.path);
            let unknown = f.rests && !force && f.awaits_folder.is_none();
            let requested = force || !(unknown || current(&f));
            if let Some(full) = covering {
                // A forced child needs a still-outstanding *forced* dispatch,
                // never a cached pass or a run already credited to its parent.
                let covered = full.selected.get(&file).is_some_and(|input| {
                    input.key == f.key
                        && (!requested
                            || (input.requested
                                && input.run.is_none()
                                && (!force || input.strict)
                                && (f.looks_again
                                    || matches!(f.phase, Some(Phase::Queued | Phase::Running(_))))))
                });
                if !covered {
                    return Err(io::ErrorKind::WouldBlock.into());
                }
            }
            if requested {
                active.queue.push(file.clone());
            }
            active.selected.insert(
                file,
                Input {
                    requested,
                    unknown,
                    // A covered lane's files are its parent's to dispatch.
                    asked: covering.is_some(),
                    ..Input::new(&f, force)
                },
            );
        }
        let write = store::open(owner, &active)?;
        let opening = Slot::Opening(active, write, reply);
        if covering.is_some() {
            self.children.push(opening);
        } else {
            self.owner = opening;
        }
        Ok(None)
    }

    pub fn tick(&mut self, owner: &Owner, e: &mut WorktreeEngine) -> io::Result<()> {
        self.resume(owner, e)?;
        for child in &mut self.children {
            child.tick(owner, e)?;
        }
        self.children.retain(Slot::busy);
        self.owner.tick(owner, e)?;
        if let Slot::Running(active) = &self.owner
            && active.warmup.is_some()
        {
            e.observe_warmup(&active.id, |file| {
                active
                    .selected
                    .get(file)
                    .is_some_and(|i| i.asked && i.run.is_none())
            });
        }
        Ok(())
    }

    pub fn capture(&mut self, e: &WorktreeEngine) -> Option<String> {
        for child in &mut self.children {
            child.capture(e);
        }
        self.owner.capture(e)
    }
}
