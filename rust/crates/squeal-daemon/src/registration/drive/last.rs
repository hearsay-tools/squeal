//! 032-739: a stop ends the runs, but not what they had found by then.
use super::*;

/// The client of a stop waits 30 s at least. Whoever stops with nothing
/// finished does not wait here for more than the cancel itself.
const LIMIT: Duration = Duration::from_secs(10);

impl Driver {
    /// Cancel the runs and save the files that had ended in them, as after any
    /// other cancel: a full look compares what they ran on. Nothing starts.
    pub(super) fn save_finished(&mut self, owner: &Owner, j: &mut Journal) {
        if !j.engine().has_unsaved_runs() {
            return;
        }
        if let Err(e) = self.try_save_finished(owner, j) {
            eprintln!("saving the last results of {}: {e}", owner.id);
        }
    }

    fn try_save_finished(&mut self, owner: &Owner, j: &mut Journal) -> io::Result<()> {
        let end = Instant::now() + LIMIT;
        j.engine_mut().stop_runs()?;
        while j.engine().has_unsaved_runs() && Instant::now() < end {
            if j.engine().pending().is_none() {
                j.sync_shared()?;
            }
            let now = owner.pool.now();
            let at = epoch()?;
            let revision = j.engine().ledger().number();
            j.engine_mut().step_collect(
                now,
                at,
                |_| None,
                || None,
                |text, topic| self.notes.push(at, revision, text, topic),
            )?;
            // What it could not do now, it would only try again later.
            if j.engine().control().problem.is_some() {
                break;
            }
            match j.poll_attributed(epoch()?, |e| self.checkpoint.capture(e))? {
                Progress::Committed(_) => self.checkpoint.recheck(),
                Progress::Idle | Progress::Pending => thread::sleep(Duration::from_millis(2)),
            }
        }
        Ok(())
    }
}
