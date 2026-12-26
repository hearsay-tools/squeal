//! An engine that still lists a repository cannot answer for all of it. But it
//! may have listed and run the tests of an edit first, and answers for those. So
//! a hook with news of tests asks it about the files of its message alone
//! (032-715). One that has listed all, but did not answer for all of it in time,
//! is asked the same way in the time that the hook has left (032-926). Only a yes
//! for every file, at the key and with the results that the message has, makes it
//! a confirmed one. Whatever else comes leaves the hook as it was without the
//! question.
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
    by: Option<Instant>,
    pub(crate) took: Option<(Duration, bool)>,
}

impl Question {
    /// None where the engine has nothing that it can compare now.
    pub(crate) fn new(handle: &Handle, consumer: &str) -> Option<Self> {
        let consumer = format!("{consumer}\nnamed");
        // As `Owner::answers`: not beside a failed runner, whose files have no key.
        let last = handle.last().ok().filter(|o| o.failed_runners == 0);
        let compares = last.is_some_and(|o| o.first || o.ready || o.stands);
        (compares && handle.comparison() < SLOW && !handle.paused(&consumer)).then(|| Self {
            handle: handle.clone(),
            consumer,
            by: None,
            took: None,
        })
    }

    /// It waits no longer than until then. That short wait keeps no later hook
    /// from asking.
    pub(crate) fn until(self, by: Instant) -> Self {
        Self {
            by: Some(by),
            ..self
        }
    }

    /// The engine's word on these files, if there is time to ask for it.
    fn ask(&mut self, files: Vec<TestFileRef>, end: Instant) -> Option<Evidence> {
        let began = Instant::now();
        let by = end.checked_sub(REST).filter(|by| *by > began)?;
        let by = self.by.map_or(by, |most| by.min(most));
        if self.handle.comparison() >= by - began {
            return None;
        }
        #[cfg(test)]
        if let Some(run) = BEFORE_QUESTION.take() {
            run();
        }
        let answer = self.handle.named(files, by);
        self.took = Some((began.elapsed(), false));
        let timed_out = |e: &io::Error| e.kind() == io::ErrorKind::TimedOut;
        if self.by.is_none() && answer.as_ref().is_err_and(timed_out) {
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
