//! What a waiter knew that did not wake after its news. It wakes only for the
//! files that the ended turn still waits for, at the keys recorded with that
//! end. So it stays asleep for one of three reasons, and the output of a test
//! that failed once in a hundred runs has to tell them apart:
//! the test still runs (it stands at the gate again, or has no result), its
//! result has another key, or the end no longer waits for it.
use super::resumed::{Idle, alive};
use super::*;

/// For news that is there. On a loaded host it can come late.
const NEWS: Duration = Duration::from_secs(20);

impl Idle {
    /// The waiter's output once its news is out.
    pub(super) fn woken(&mut self) -> Output {
        let by = Instant::now() + NEWS;
        while alive(&mut self.waiter) {
            assert!(
                Instant::now() < by,
                "waiter still waiting: {}",
                self.asleep()
            );
            thread::sleep(Duration::from_millis(20));
        }
        self.waiter.0.take().unwrap().wait_with_output().unwrap()
    }

    fn asleep(&mut self) -> String {
        const KEY: &str = "SELECT key,pending FROM test_file_keys
            WHERE worktree_id=? AND path='x.test.mjs'";
        type Row = (Option<String>, Option<String>);
        let key: rusqlite::Result<Row> =
            db(&self.repo).query_row(KEY, [worktree(&self.repo)], |r| Ok((r.get(0)?, r.get(1)?)));
        let waits = turn(&self.repo, &self.key).1.idle;
        let waits = waits.map(|i| (i.revision, i.files, i.keys, i.new_files));
        let results = results(&self.repo, "x.test.mjs");
        let runs = runs(&self.repo, "x.test.mjs");
        let gate = self.listener.accept().is_ok();
        // Last, it tells the news: whether the failure itself was lost.
        let told = text(&batch(&self.repo)).contains("intentional");
        format!(
            "at the gate again: {gate}; key and pending {key:?}; the end waits for {waits:?}; \
             results {results:?}; runs {runs:?}; the next hook tells the failure: {told}"
        )
    }
}
