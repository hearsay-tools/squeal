use super::*;

impl Slot {
    pub(super) fn busy(&self) -> bool {
        !matches!(self, Self::Idle)
    }
    pub(super) fn opening(&self) -> bool {
        matches!(self, Self::Opening(..))
    }
    pub(super) fn recheck(&mut self) {
        if let Self::Running(active) = self {
            active.dirty = true;
        }
    }

    pub(super) fn tick(
        &mut self,
        owner: &Owner,
        e: &mut WorktreeEngine,
        dispatch: bool,
    ) -> io::Result<()> {
        let writer = &owner.pool.writer;
        *self = match std::mem::take(self) {
            Self::Idle => Self::Idle,
            Self::Opening(active, write, reply) => match write.poll(writer) {
                Ok(Step::Pending(write)) => Self::Opening(active, write, reply),
                Ok(Step::Committed(())) => {
                    if let Some(reply) = reply {
                        let _ = reply.try_send(Ok(active.receipt()));
                    }
                    if dispatch && let Err(error) = active.dispatch(e) {
                        eprintln!("checkpoint {}: {error}", active.id);
                        Self::Closing(store::finish(owner, active, "abandoned")?)
                    } else {
                        Self::Running(active)
                    }
                }
                Err(error) => {
                    let Some(reply) = reply else {
                        return Err(error);
                    };
                    let _ = reply.try_send(Err(io::Error::other(error)));
                    Self::Idle
                }
            },
            Self::Running(mut active) => match active.terminal(e) {
                Some(end) => Self::Closing(store::finish(owner, active, end)?),
                None => Self::Running(active),
            },
            Self::Closing(write) => match write.poll(writer)? {
                Step::Pending(write) => Self::Closing(write),
                Step::Committed(()) => Self::Idle,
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

    pub(super) fn drain(self, owner: &Owner) -> io::Result<Option<Active>> {
        let writer = &owner.pool.writer;
        match self {
            Self::Idle => Ok(None),
            Self::Closing(write) => write.wait(writer).map(|_| None),
            Self::Opening(active, write, _) => write.wait(writer).map(|_| Some(active)),
            Self::Running(active) => Ok(Some(active)),
        }
    }
}
