//! Optional progress bookkeeping never delays a tool or owns test news.
use super::*;
use crate::writer::Completion;

impl<E, P> Authority<E, P> {
    /// One pending note per consumer, queued before returning to the tool.
    /// Lifecycle drains fence it; `apply` checks the durable generation.
    /// A lost note may lose progress text, never a failure or recovery.
    pub(crate) fn note(
        &self,
        pin: &Pin,
        apply: impl Fn(&Transaction<'_>) -> rusqlite::Result<()> + Send + 'static,
    ) -> Result<(), Error> {
        self.access(pin, |slot| {
            match slot.note.as_mut().and_then(Ticket::poll) {
                None if slot.note.is_some() => return Ok(()),
                Some(Completion::RolledBack { error, .. } | Completion::Ambiguous(error)) => {
                    eprintln!(
                        "squeal daemon: progress note for {}: {error}",
                        self.worktree
                    );
                }
                _ => (),
            }
            let job = Job::new(self.worktree.clone(), Priority::Edit, apply).settlement();
            slot.note = Some(self.enqueue(StoreKind::Main, job)?);
            Ok(())
        })
    }
}
