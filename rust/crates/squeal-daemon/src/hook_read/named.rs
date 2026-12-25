//! An engine that still lists a repository cannot answer for all of it. But it
//! may have listed and run the tests of an edit first, and answers for those. So
//! a hook with news of tests asks it about the files of its message alone
//! (032-715). Only a yes for every file, at the key and with the results that
//! the message has, makes it a confirmed one. Whatever else comes leaves the
//! hook as it was without the question.
use super::*;
use crate::registration::Handle;
use std::time::Duration;

/// Kept for what follows a question without a yes: the hook's own proof of its
/// passes, the message and its vote.
const REST: Duration = Duration::from_millis(600);
/// An engine whose comparison takes longer is not asked. The first question
/// finds that out.
const SLOW: Duration = Duration::from_millis(800);

/// One hook asks one question.
pub(crate) struct Question {
    handle: Handle,
    /// After a question without an answer the next hooks of this agent wait
    /// for none.
    consumer: String,
    pub(crate) took: Option<(Duration, bool)>,
}

impl Question {
    /// None without a first part: then the engine answers for all files, or has
    /// just not done so.
    pub(crate) fn new(handle: &Handle, consumer: &str) -> Option<Self> {
        let consumer = format!("{consumer}\nnamed");
        let first = handle.last().is_ok_and(|o| o.first);
        (first && handle.comparison() < SLOW && !handle.paused(&consumer)).then(|| Self {
            handle: handle.clone(),
            consumer,
            took: None,
        })
    }

    /// The engine's word on these files, if there is time to ask for it.
    fn ask(&mut self, files: Vec<TestFileRef>, end: Instant) -> Option<Evidence> {
        let began = Instant::now();
        let by = end.checked_sub(REST).filter(|by| *by > began)?;
        if self.handle.comparison() >= by - began {
            return None;
        }
        #[cfg(test)]
        if let Some(run) = BEFORE_QUESTION.take() {
            run();
        }
        let answer = self.handle.named(files, by);
        self.took = Some((began.elapsed(), false));
        if answer
            .as_ref()
            .is_err_and(|e| e.kind() == io::ErrorKind::TimedOut)
        {
            self.handle.pause(self.consumer.clone());
        }
        answer.ok()
    }
}

impl Step<'_> {
    /// Whether the message in `draft` is now a confirmed one, with its passes.
    pub(super) fn confirm(
        &self,
        question: &mut Question,
        draft: &mut delivery::Draft<'_>,
    ) -> io::Result<bool> {
        let Some(mut told) = draft.news().map_err(io::Error::other)? else {
            return Ok(false);
        };
        let files = told.names().cloned().collect();
        let Some(answer) = question.ask(files, self.guard.end) else {
            return Ok(false);
        };
        let ext = self.guard.external();
        if !answer.fresh
            || answer.registration != question.handle.incarnation()
            || answer.worktree != ext.worktree()
            || answer.loaded() != ext.policy()
            || !told.confirmed_by(&answer)
        {
            return Ok(false);
        }
        #[cfg(test)]
        if let Some(run) = AFTER_LOOK.take() {
            run();
        }
        self.compare_outside()?;
        // The last snapshot has what the engine said and the message says.
        let same = writer::snapshot(self.scratch, StoreKind::Main, |tx| {
            if !told.replaced(tx, &answer)?.is_empty() {
                return Ok(false);
            }
            draft.confirm(tx, ext, &answer)?;
            Ok(true)
        })?;
        question.took = question.took.map(|(took, _)| (took, same));
        Ok(same && question.handle.live().is_ok())
    }
}
