//! One explicit checkpoint per registration. The caller need not wait: the
//! owner drives both writes, and the journal attributes the actual run.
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

#[derive(Default)]
pub(super) enum Tracker {
    #[default]
    Idle,
    Opening(Active, Request<()>, Reply),
    Running(Active),
    Closing(Request<()>),
}

pub(super) struct Active {
    id: String,
    revision: i64,
    withdrawals: i64,
    fast: bool,
    force: bool,
    queue: Vec<TestFileRef>,
    selected: HashMap<TestFileRef, Input>,
    dirty: bool,
}

struct Input {
    key: String,
    requested: bool,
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
        for chunk in self.queue.chunks(1024) {
            if self.force {
                e.request_live_forced(chunk)?;
            } else {
                e.request_backlog(chunk)?;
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
            if !current(&f) || (self.force && input.run.as_ref() != f.known.map(|k| &k.run.run_id))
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
        !matches!(self, Self::Idle)
    }
    pub fn opening(&self) -> bool {
        matches!(self, Self::Opening(..))
    }
    pub fn recheck(&mut self) {
        if let Self::Running(active) = self {
            active.dirty = true;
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
        if let Self::Running(active) = self
            && active.revision == revision
            && active.withdrawals == withdrawals
            && (!force || active.selected.values().all(|i| i.run.is_none()))
            && active.fast == fast
            && active.force == force
        {
            return Ok(Some(active.receipt()));
        }
        // Do not attribute an older in-flight tier to a new forced request.
        if self.busy() || (force && c.running) {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let mut active = Active {
            id: store::uuid()?,
            revision,
            withdrawals,
            fast,
            force,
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
            if requested {
                active.queue.push(file.clone());
            }
            active.selected.insert(
                file,
                Input {
                    key: f.key.to_owned(),
                    requested,
                    run: None,
                },
            );
        }
        let write = store::open(owner, &active)?;
        *self = Self::Opening(active, write, call.reply.clone());
        Ok(None)
    }

    pub fn tick(&mut self, owner: &Owner, e: &mut WorktreeEngine) -> io::Result<()> {
        let writer = &owner.pool.writer;
        *self = match std::mem::take(self) {
            Self::Idle => Self::Idle,
            Self::Opening(active, write, reply) => match write.poll(writer) {
                Ok(Step::Pending(write)) => Self::Opening(active, write, reply),
                Ok(Step::Committed(())) => {
                    let _ = reply.try_send(Ok(active.receipt()));
                    if let Err(error) = active.dispatch(e) {
                        eprintln!("checkpoint {}: {error}", active.id);
                        Self::Closing(store::finish(owner, active.id, "abandoned")?)
                    } else {
                        Self::Running(active)
                    }
                }
                Err(error) => {
                    let _ = reply.try_send(Err(io::Error::other(error)));
                    Self::Idle
                }
            },
            Self::Running(mut active) => match active.terminal(e) {
                Some(end) => Self::Closing(store::finish(owner, active.id, end)?),
                None => Self::Running(active),
            },
            Self::Closing(write) => match write.poll(writer)? {
                Step::Pending(write) => Self::Closing(write),
                Step::Committed(()) => Self::Idle,
            },
        };
        Ok(())
    }

    pub fn capture(&mut self, e: &WorktreeEngine) -> Option<String> {
        let Self::Running(active) = self else {
            return None;
        };
        let batch = e.pending_run()?.batch;
        if batch.run.revision != active.revision {
            return None;
        }
        let mut matched = false;
        for file in &batch.files {
            if let Some(input) = active.selected.get_mut(&file.file)
                && input.run.is_none()
                && input.requested
                && input.key == file.key
            {
                matched = true;
                if file.decision == Decision::Accepted {
                    input.run = Some(batch.run.run_id.clone());
                }
            }
        }
        matched.then(|| active.id.clone())
    }

    pub fn stop(self, owner: &Owner) -> io::Result<()> {
        let writer = &owner.pool.writer;
        match self {
            Self::Idle => Ok(()),
            Self::Closing(write) => write.wait(writer),
            Self::Opening(active, _, _) | Self::Running(active) => {
                store::finish(owner, active.id, "abandoned")?.wait(writer)
            }
        }
    }
}
