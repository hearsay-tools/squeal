//! Spec 019 D5. One report decision per acknowledged, non-watch HEAD.
//! Keep the last look separate from the ledger (watch batches see rebase steps).
pub(super) mod lint;
mod store;
mod tests;
mod tree;
use super::*;
use crate::registration::Pool;
use squeal_json::{Object, Value, object, parse};
use squeal_scheduler::Phase;
use std::time::Instant;
use tree::Side;

pub(super) struct Reports {
    seen: Option<String>,
    published: Arc<Mutex<Option<String>>>,
    pending: Option<Preparation>,
    saving: Option<store::Saving>,
    seeded: bool,
    reports: Vec<Value>,
    pub(super) reconcile: bool,
    pub(super) checked: Option<(u64, u64)>,
}

// One in-flight Git read per root. No connection or engine reference crosses
// the thread boundary. Only an unchanged ledger snapshot can spend its answer.
struct Preparation {
    input: Arc<Input>,
    before: Option<String>,
    moved: bool,
    at: i64,
    job: thread::JoinHandle<io::Result<Side>>,
}
impl Drop for Reports {
    fn drop(&mut self) {
        if let Some(read) = self.pending.take() {
            let _ = read.job.join();
        }
    }
}

impl Analysis {
    pub(in crate::registration) fn report(
        &mut self,
        pool: &Pool,
        e: &mut WorktreeEngine,
        explicit: bool,
    ) -> io::Result<()> {
        self.reports.poll(pool)?;
        if !explicit
            && !self.reports.reconcile
            && !self.preparing()
            && self
                .reports
                .reports
                .first()
                .is_none_or(|r| r.get("waiting").is_none())
        {
            return Ok(());
        }
        let c = e.control();
        // A lint-only pass can finish after the test hosts have gone quiet.
        // Wake once for its new evidence, not for unrequested pending work.
        if c.quiet
            && c.ready
            && self
                .reports
                .checked
                .is_some_and(|(_, stamp)| stamp != self.lint.finished())
        {
            e.reconcile();
            return Ok(());
        }
        if self.reports.saving.is_some() || self.dirty || self.held || !c.ready || c.quiet {
            return Ok(());
        }
        let Some(input) = self.last.clone() else {
            return Ok(());
        };
        if let Some(read) = self.reports.pending.as_ref() {
            if !read.job.is_finished() {
                return Ok(());
            }
            let read = self.reports.pending.take().unwrap();
            if Arc::ptr_eq(&input.files, &read.input.files) {
                return self.finish_report(pool, e, read);
            }
            // A re-key or edit superseded the snapshot. Compare the same
            // commit again; a different watch HEAD still awaits a full pass.
            self.reports.reconcile |= input.head == read.input.head;
        }
        let Some(head) = input.head.as_deref() else {
            self.reports.reconcile = false;
            return Ok(());
        };
        let moved = self.reports.seen.as_deref() != Some(head);
        let pass = std::mem::take(&mut self.reports.reconcile) || explicit;
        let before = if moved {
            // An interactive rebase can pause long enough for an idle pass
            // (or a tool) to see a temporary HEAD. Keep the original base.
            if !pass
                || squeal_store::layout::git_dir_of(input.env.root())
                    .ok()
                    .flatten()
                    .is_some_and(|git| {
                        git.join("rebase-merge").is_dir() || git.join("rebase-apply").is_dir()
                    })
            {
                return Ok(());
            }
            if let Some(report) = self.reports.reports.iter().find(|r| r["commit"] == head) {
                return self.reports.save(pool, e.worktree(), head, report.clone());
            }
            e.commit_moment();
            self.reports.seen.as_deref()
        } else {
            let Some(newest) = self
                .reports
                .reports
                .first()
                .filter(|r| r.get("waiting").is_some())
            else {
                return Ok(());
            };
            // Poll only after publication, not once per idle owner turn.
            let stamp = (e.ledger().epoch(), self.lint.finished());
            if !pass && self.reports.checked == Some(stamp) {
                return Ok(());
            }
            self.reports.checked = Some(stamp);
            if !tests::ended(e, &newest["waiting"]["tests"])
                || !lint::ended(pool, &input, e.worktree(), newest, self.lint.status()?)
            {
                return Ok(());
            }
            newest["from"].as_str()
        };
        let scratch = pool.scratch.clone();
        let captured = input.clone();
        let head = head.to_owned();
        let from = before.map(str::to_owned);
        let job = thread::Builder::new()
            .name("commit-git".into())
            .spawn(move || Side::read(&scratch, &captured, &head, from.as_deref()))?;
        self.reports.pending = Some(Preparation {
            input,
            before: before.map(str::to_owned),
            moved,
            at: epoch()?,
            job,
        });
        Ok(())
    }

    pub(in crate::registration) fn preparing(&self) -> bool {
        self.reports.pending.is_some() || self.reports.saving.is_some()
    }

    fn finish_report(
        &mut self,
        pool: &Pool,
        e: &mut WorktreeEngine,
        read: Preparation,
    ) -> io::Result<()> {
        let Preparation {
            input,
            before,
            moved,
            at,
            job,
        } = read;
        let result = job
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("commit Git reader failed")));
        let input = input.as_ref();
        let head = input.head.as_deref().unwrap();
        let mut entry = Object::new();
        entry.insert("commit", head);
        entry.insert("revision", input.revision);
        entry.insert("at", at);
        let result = result.and_then(|mut side| {
            side.finish(e);
            let (counts, waiting) = tests::tally(pool, input, e, &self.walks, &side, moved)?;
            if let Some(from) = before {
                entry.insert("from", from);
            }
            entry.insert("tests", counts);
            let listed = if moved {
                input.revision
            } else {
                self.reports.reports[0]["revision"]
                    .as_i64()
                    .unwrap_or(input.revision)
            };
            let mut lint_wait = vec![];
            if let Some(lint) = lint::tally(pool, input, e.worktree(), &side, listed, moved) {
                entry.insert("lint", lint.counts);
                lint_wait = lint.waiting;
                if !lint.releases.is_empty() {
                    let next = self.last.as_mut().unwrap();
                    Arc::make_mut(next).releases = Arc::new(Mutex::new(lint.releases));
                    self.lint.replace(Some(next.clone()));
                }
            }
            if !moved {
                entry.insert("updated", true);
            } else if !waiting.is_empty() || !lint_wait.is_empty() {
                entry.insert("waiting", object! {"tests"=>waiting,"lint"=>lint_wait});
            }
            Ok(())
        });
        if let Err(error) = result {
            entry.insert("failed", error.to_string());
        }
        self.reports.save(pool, e.worktree(), head, entry.into())
    }
}
