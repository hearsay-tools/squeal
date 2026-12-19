//! Only the owning checkpoint dispatches and receives run attribution. A
//! covered fast lane has an independent durable lifetime, not a second queue.
mod owed;
mod slot;
mod store;
use super::{Call, Command, Explicit, Owner, Response, WorktreeEngine, epoch};
use crate::journal::queue::{Request, Step};
use squeal_engine::{
    assembly::FileView,
    outcomes::{Decision, Outcome},
};
use squeal_scheduler::Phase;
use squeal_store::repos::TestFileRef;
use std::{collections::HashMap, io, sync::mpsc::SyncSender};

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
    Closing(Request<()>),
}

pub(super) struct Active {
    id: String,
    joined: Vec<String>,
    revision: i64,
    withdrawals: i64,
    fast: bool,
    // A resumed request can span revisions; never issue its old ID as a new receipt.
    force: Option<bool>,
    queue: Vec<TestFileRef>,
    selected: HashMap<TestFileRef, Input>,
    dirty: bool,
}

struct Input {
    key: String,
    requested: bool,
    strict: bool,
    // Only the journal's own accepted run can satisfy --force.
    run: Option<String>,
}

fn current(f: &FileView<'_>) -> bool {
    f.current
        && f.known.is_some_and(|k| {
            !k.states.is_empty() && k.states.iter().all(|s| s.outcome != Outcome::Unknown)
        })
}

impl Active {
    fn receipt(&self) -> Response {
        Response::Checkpoint(squeal_json::object! {
            "id"=>&self.id, "revision"=>self.revision, "total"=>self.selected.len() as i64,
            "queued"=>self.queue.len() as i64
        })
    }

    fn dispatch(&self, e: &mut WorktreeEngine) -> io::Result<()> {
        let c = e.control();
        if !c.ready
            || c.revision != self.revision
            || c.quiet
            || e.tentative_inventory()
            || e.status_view().withdrawals() as i64 != self.withdrawals
        {
            return Err(io::Error::other(
                "inventory changed before checkpoint dispatch",
            ));
        }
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

    fn terminal(&mut self, e: &WorktreeEngine) -> Option<&'static str> {
        let view = e.status_view();
        let c = view.control();
        if c.revision != self.revision || c.conflict || c.problem.is_some() {
            return Some("abandoned");
        }
        if !self.dirty || !c.ready || c.quiet || (c.running && !c.executing) {
            return None;
        }
        self.dirty = false;
        let mut seen = 0;
        for row in view.file_details() {
            if self.fast && !row.owner.is_some_and(|g| g.name == "tests") {
                continue;
            }
            let f = row.file;
            let Some(input) = self.selected.get(&TestFileRef::new(f.project, f.path)) else {
                return Some("abandoned");
            };
            if f.key != input.key {
                return Some("abandoned");
            }
            if matches!(f.phase, Some(Phase::Queued | Phase::Running(_))) {
                return None;
            }
            if !current(&f)
                || (input.strict && input.run.as_ref() != f.known.map(|k| &k.run.run_id))
            {
                return Some("abandoned");
            }
            seen += 1;
        }
        Some(
            if seen == self.selected.len() && view.omitted() == Some(0) && !e.tentative_inventory()
            {
                "completed"
            } else {
                "abandoned"
            },
        )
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
        if !c.ready || e.tentative_inventory() || view.omitted() != Some(0) {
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
            fast,
            force: Some(force),
            queue: vec![],
            selected: HashMap::new(),
            dirty: true,
        };
        for row in view.file_details() {
            if fast && !row.owner.is_some_and(|g| g.name == "tests") {
                continue;
            }
            let f = row.file;
            let file = TestFileRef::new(f.project, f.path);
            let requested = force || !current(&f);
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
        self.resume(owner, e);
        for child in &mut self.children {
            child.tick(owner, e, false)?;
        }
        self.children.retain(Slot::busy);
        self.owner.tick(owner, e, true)
    }

    pub fn capture(&mut self, e: &WorktreeEngine) -> Option<String> {
        for child in &mut self.children {
            child.capture(e);
        }
        self.owner.capture(e)
    }
}
