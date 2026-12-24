//! Only the owning checkpoint dispatches and receives run attribution. A
//! covered fast lane has an independent durable lifetime, not a second queue.
mod owed;
mod slot;
mod store;
#[cfg(test)]
#[path = "../../../tests/registration/checkpoint.rs"]
mod tests;
use super::{Call, Command, Explicit, Owner, Response, WorktreeEngine, epoch};
use crate::journal::queue::{Request, Step};
use squeal_engine::{
    assembly::{FileDetailView, FileView},
    outcomes::{Decision, Outcome},
};
use squeal_policy::LoadedPolicy;
use squeal_scheduler::Phase;
use squeal_store::repos::TestFileRef;
use std::{
    collections::HashMap,
    io,
    sync::{Arc, mpsc::SyncSender},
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
    // Set once with `selected` and never replaced. Only a resume rebuilds the
    // two, and it has to prove them equal to the stored original (`owed`).
    policy: Arc<LoadedPolicy>,
    fast: bool,
    // A resumed request has no kind of its own; never issue its old ID as a new receipt.
    force: Option<bool>,
    queue: Vec<TestFileRef>,
    selected: HashMap<TestFileRef, Input>,
    dirty: bool,
    // Its queue still has to reach the scheduler, at a published inventory.
    unsent: bool,
}

/// What the published inventory says about a selection.
enum Check {
    /// A listing, a keying or a write is pending: neither complete nor abandon.
    Unpublished,
    /// Set, keys and config are as selected; results are still owed.
    Held,
    End(&'static str),
}

struct Input {
    key: String,
    requested: bool,
    strict: bool,
    // It rested when it was selected (032-585), so it has no result and gets no
    // run from here. Later runs and keys of it change nothing.
    unknown: bool,
    // Only the journal's own accepted run can satisfy --force.
    run: Option<String>,
}

fn current(f: &FileView<'_>) -> bool {
    f.current
        && f.known.is_some_and(|k| {
            !k.states.is_empty() && k.states.iter().all(|s| s.outcome != Outcome::Unknown)
        })
}

/// Neither incomplete nor unmade, yet not keyed: the index awaits a keying.
fn stale(row: &FileDetailView<'_>) -> bool {
    !row.keyed && row.incomplete.is_none() && row.unmade == 0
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
        self.unsent = false;
        self.dirty = true;
        for group in self
            .queue
            .chunk_by(|a, b| self.selected[a].strict == self.selected[b].strict)
        {
            for chunk in group.chunks(1024) {
                if self.selected[&chunk[0]].strict {
                    e.request_live_forced(chunk)?;
                } else {
                    e.request_backlog(chunk)?;
                }
            }
        }
        Ok(())
    }

    /// A newer revision alone ends nothing (005 D1, 011-500). A published one
    /// that moved the set, a key or the config ends the checkpoint at once,
    /// also when a later one moves it back.
    fn check(&mut self, e: &WorktreeEngine) -> Check {
        let view = e.status_view();
        let c = view.control();
        if c.conflict || c.problem.is_some() {
            return Check::End("abandoned");
        }
        if !self.dirty
            || !c.ready
            || c.quiet
            || c.settling
            || e.tentative_inventory()
            || view.omitted().is_none()
        {
            return Check::Unpublished;
        }
        let policy = view.policy();
        if !Arc::ptr_eq(&policy, &self.policy) && policy.policy != self.policy.policy {
            return Check::End("abandoned");
        }
        let (mut seen, mut owed, mut unproved, mut unknown) = (0, self.unsent, false, false);
        for row in view.file_details() {
            if stale(&row) {
                return Check::Unpublished;
            }
            if self.fast && !row.owner.is_some_and(|g| g.name == "tests") {
                continue;
            }
            let f = row.file;
            let Some(input) = self
                .selected
                .get(&TestFileRef::new(f.project, f.path))
                .filter(|input| input.unknown || input.key == f.key)
            else {
                return Check::End("abandoned");
            };
            seen += 1;
            if input.unknown || (f.rests && !input.strict) {
                unknown = true;
                continue;
            }
            if matches!(f.phase, Some(Phase::Queued | Phase::Running(_))) {
                owed = true;
            } else {
                unproved |= !current(&f)
                    || (input.strict && input.run.as_ref() != f.known.map(|k| &k.run.run_id));
            }
        }
        self.dirty = false;
        if seen != self.selected.len() || (unproved && !self.unsent) {
            return Check::End("abandoned");
        }
        self.revision = c.revision;
        self.withdrawals = view.withdrawals() as i64;
        if owed {
            Check::Held
        } else if c.failed_runners > 0 || unknown {
            // 003-52: the healthy files are done. A failed runner's are in no selection.
            // 032-585: nor is a suite complete with a file that rests.
            Check::End("abandoned")
        } else {
            Check::End("completed")
        }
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
    pub fn start(&mut self, owner: &Owner, e: &WorktreeEngine, call: Call) {
        let reply = match self.admit(owner, e, &call) {
            Ok(None) => return, // the opening write now owns the reply
            Ok(Some(receipt)) => Ok(receipt),
            Err(error) => Err(error),
        };
        let _ = call.reply.try_send(reply);
    }
    fn admit(
        &mut self,
        owner: &Owner,
        e: &WorktreeEngine,
        call: &Call,
    ) -> io::Result<Option<Response>> {
        let Command::Explicit(Explicit::Checkpoint {
            revision,
            withdrawals,
            fast,
            force,
        }) = call.command
        else {
            unreachable!()
        };
        let view = e.status_view();
        let c = view.control();
        if !owner.pool.scratch.is_live()
            || c.revision != revision
            || view.withdrawals() as i64 != withdrawals
            || c.conflict
            || c.quiet
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if !c.ready || e.tentative_inventory() || view.omitted().is_none() {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let mut covering = None;
        for slot in std::iter::once(&self.owner).chain(&self.children) {
            if let Slot::Running(active) = slot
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
            queue: vec![],
            selected: HashMap::new(),
            dirty: true,
            // A covered lane's files are its parent's to dispatch.
            unsent: covering.is_none(),
        };
        for row in view.file_details() {
            if fast && !row.owner.is_some_and(|g| g.name == "tests") {
                continue;
            }
            let f = row.file;
            let file = TestFileRef::new(f.project, f.path);
            let unknown = f.rests && !force;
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
                                && matches!(f.phase, Some(Phase::Queued | Phase::Running(_)))))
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
                    key: f.key.to_owned(),
                    requested,
                    strict: force,
                    unknown,
                    run: None,
                },
            );
        }
        let write = store::open(owner, &active)?;
        let opening = Slot::Opening(active, write, Some(call.reply.clone()));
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
        self.owner.tick(owner, e)
    }

    pub fn capture(&mut self, e: &WorktreeEngine) -> Option<String> {
        for child in &mut self.children {
            child.capture(e);
        }
        self.owner.capture(e)
    }
}
