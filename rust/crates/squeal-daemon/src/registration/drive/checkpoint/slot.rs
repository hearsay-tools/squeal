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
        let end = match active.check(e) {
            Check::Held if active.unsent => match active.dispatch(e) {
                Ok(()) => return Ok(Self::Running(active)),
                Err(error) => {
                    eprintln!("checkpoint {}: {error}", active.id);
                    "abandoned"
                }
            },
            Check::Unpublished | Check::Held => return Ok(Self::Running(active)),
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
        // The parent's result can arrive while the child row is committing.
        let (Self::Running(active) | Self::Opening(active, ..)) = self else {
            return None;
        };
        let batch = e.pending_run()?.batch;
        // Later is fine: the key below is the selected one, and only an
        // accepted result counts, never a run whose inputs moved under it.
        if batch.run.revision < active.since {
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
