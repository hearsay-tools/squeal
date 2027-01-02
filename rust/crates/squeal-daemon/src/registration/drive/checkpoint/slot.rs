use super::*;

impl Slot {
    pub(super) fn busy(&self) -> bool {
        !matches!(self, Self::Idle)
    }
    pub(super) fn opening(&self) -> bool {
        matches!(self, Self::Opening(..))
    }
    pub(super) fn recheck(&mut self) {
        // A refused completion goes back to work with what moved meanwhile.
        if let Self::Running(active) | Self::Closing(active, _) = self {
            active.dirty = true;
        }
    }

    fn advance(mut active: Active, owner: &Owner, e: &mut WorktreeEngine) -> io::Result<Self> {
        let confirmed = active.confirms;
        let check = active.check(e);
        if active.confirms && !confirmed {
            e.want_walks(active.selected.keys());
        }
        let end = match check {
            Check::Held => match active.dispatch(e) {
                Ok(()) => return Ok(Self::Running(active)),
                Err(error) => {
                    eprintln!("checkpoint {}: {error}", active.id);
                    "abandoned"
                }
            },
            Check::Unpublished => return Ok(Self::Running(active)),
            Check::End(end) => end,
        };
        let write = store::finish(&owner.id, &active, end)?;
        Ok(Self::Closing(active, write))
    }

    pub(super) fn tick(&mut self, owner: &Owner, e: &mut WorktreeEngine) -> io::Result<()> {
        let writer = &owner.pool.writer;
        *self = match std::mem::take(self) {
            Self::Idle => Self::Idle,
            Self::Opening(active, write, reply) => match write.poll(writer) {
                Ok(Step::Pending(write)) => Self::Opening(active, write, reply),
                Ok(Step::Committed(())) => {
                    if let Some(reply) = reply {
                        let _ = reply.try_send(Ok(active.receipt()));
                    }
                    Self::advance(active, owner, e)?
                }
                Err(error) => {
                    let Some(reply) = reply else {
                        return Err(error);
                    };
                    let _ = reply.try_send(Err(io::Error::other(error)));
                    Self::Idle
                }
            },
            Self::Running(active) => Self::advance(active, owner, e)?,
            Self::Closing(active, write) => match write.poll(writer)? {
                Step::Pending(write) => Self::Closing(active, write),
                Step::Committed(true) => Self::Idle,
                // The revision that refused it rechecks the selection at its own commit.
                Step::Committed(false) => Self::Running(active),
            },
        };
        Ok(())
    }

    pub(super) fn capture(&mut self, e: &WorktreeEngine) -> Option<String> {
        // The parent's result can arrive while the child row is committing. One
        // that comes while ours closes is no run of ours any more, but the
        // close can be refused.
        let (active, closing) = match self {
            Self::Running(active) | Self::Opening(active, ..) => (active, false),
            Self::Closing(active, _) => (active, true),
            Self::Idle => return None,
        };
        let batch = e.pending_run()?.batch;
        // Later is fine: only an accepted result counts, never a run whose
        // inputs moved under it, and `check` holds its key against the file's.
        if batch.run.revision < active.since {
            return None;
        }
        if let Some(reads) = &mut active.warmup {
            // Never credit another request, not even a run at this exact key.
            if !e.pending_warmup(&active.id) {
                return None;
            }
            reads.capture(e, &active.selected);
        }
        let mut matched = false;
        for file in &batch.files {
            let Some(input) = active.selected.get_mut(&file.file) else {
                continue;
            };
            let first = input.run.is_none();
            if first && (closing || !input.requested) {
                continue;
            }
            matched |= first;
            // Somebody can retry a file that we have the run of. The later run
            // has the result from then on, so it is the one that counts (032-1046).
            if file.decision == Decision::Accepted {
                input.run = Some(batch.run.run_id.clone());
            }
        }
        matched.then(|| active.id.clone())
    }

    pub(super) fn drain(self, owner: &Owner) -> io::Result<Option<Active>> {
        let writer = &owner.pool.writer;
        match self {
            Self::Idle => Ok(None),
            Self::Closing(active, write) => {
                write.wait(writer).map(|closed| (!closed).then_some(active))
            }
            Self::Opening(active, write, _) => write.wait(writer).map(|_| Some(active)),
            Self::Running(active) => Ok(Some(active)),
        }
    }
}
