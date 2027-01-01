//! Spec 019 D5. One report decision per acknowledged, non-watch HEAD.
//! Keep the last look separate from the ledger (watch batches see rebase steps).
mod lint;
mod store;
mod tests;
mod tree;
use super::*;
use crate::registration::Pool;
use crate::registration::handle::Published;
use squeal_json::{Object, Value, object, parse};
use squeal_lint::{core::LintTool, pass::LintMoment};
use squeal_scheduler::Phase;
use std::{collections::VecDeque, time::Instant};
use tree::Side;

type Intent = (LintTool, String, String);

// A report can lose its wait while its lane still owes the work. A new
// publication may list files immediately, but cannot spend an old HEAD's
// proof before the commit reader has compared the new tree with the ledger.
#[derive(Default)]
pub(super) struct Releases {
    proven: Option<String>,
    pending: std::collections::BTreeSet<Intent>,
}
impl Releases {
    fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    pub(super) fn revalidate(&mut self, input: &Input) -> io::Result<()> {
        if !self.is_empty() {
            let policy = super::lint::policy(input)?;
            self.pending.retain(|(tool, path, raw)| {
                policy.enabled
                    && policy.tools.contains(tool)
                    && policy
                        .group_of(*tool)
                        .is_some_and(|g| g.at == LintMoment::Commit)
                    && input.files.get(path).is_some_and(|f| f.blob == *raw)
            });
        }
        Ok(())
    }

    fn merge(&mut self, head: &str, side: &Side, new: Vec<Intent>) -> bool {
        self.pending.retain(|(_, path, _)| {
            side.committed.contains_key(path)
                && !side.different.contains(path)
                && !side.changed.contains(path)
        });
        self.pending.extend(new);
        self.proven = Some(head.to_owned());
        !self.is_empty()
    }

    pub(super) fn paths(&self, input: &Input, tool: LintTool) -> Vec<(String, String)> {
        if input.head != self.proven {
            return vec![];
        }
        self.pending
            .iter()
            .filter(|(t, _, _)| *t == tool)
            .map(|(_, p, b)| (p.clone(), b.clone()))
            .collect()
    }

    pub(super) fn acknowledge(&mut self, tool: LintTool, paths: Vec<(String, String)>) {
        for (path, blob) in paths {
            self.pending.remove(&(tool, path, blob));
        }
    }
}

pub(super) struct Reports {
    seen: Option<String>,
    published: Arc<Published>,
    // Only the Git comparison is disposable. Keep each acknowledged HEAD
    // through the writer acknowledgement, even across a newer inventory.
    observations: VecDeque<String>,
    staged: Option<String>,
    pending: Option<Preparation>,
    saving: Option<store::Saving>,
    seeded: bool,
    reports: Vec<Value>,
    pub(super) checked: Option<(u64, u64)>,
}

// One in-flight Git read per root. No connection or engine reference crosses
// the thread boundary. Only an unchanged ledger snapshot can spend its answer.
struct Preparation {
    input: Arc<Input>,
    head: String,
    before: Option<String>,
    moved: bool,
    revisit: Option<Value>,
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

/// Each step of a rebase is a commit, and only its end has a report.
fn rebasing(root: &std::path::Path) -> bool {
    let git = squeal_store::layout::git_dir_of(root).ok().flatten();
    git.is_some_and(|git| git.join("rebase-merge").is_dir() || git.join("rebase-apply").is_dir())
}

impl Reports {
    fn last_look(&self) -> Option<&str> {
        let last = self.observations.back().or(self.seen.as_ref());
        last.map(String::as_str)
    }

    pub(super) fn stage(&mut self, root: &std::path::Path, head: Option<&str>) {
        self.staged = head
            .filter(|&h| self.last_look() != Some(h) && !rebasing(root))
            .map(str::to_owned);
    }

    pub(super) fn acknowledge(&mut self) {
        if let Some(head) = self.staged.take() {
            self.observations.push_back(head);
        }
        self.checked = None;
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
        if self.held || !c.ready || c.quiet || self.token.is_some() {
            return Ok(());
        }
        // The explicit comparison can confirm a watch publication before
        // analysis has its input. Record the confirmed HEAD now; the reader
        // still needs that input and the acknowledged walks below.
        if explicit {
            let (env, _) = e.analysis_environment();
            self.reports.stage(
                env.root(),
                e.ledger().head().and_then(|h| h.head.as_deref()),
            );
            self.reports.acknowledge();
        }
        if self.dirty {
            return Ok(());
        }
        let Some(input) = self.last.clone() else {
            return Ok(());
        };
        if self.reports.saving.is_some() {
            return Ok(());
        }
        let mut retry = false;
        if let Some(read) = self.reports.pending.as_ref() {
            if !read.job.is_finished() {
                return Ok(());
            }
            let read = self.reports.pending.take().unwrap();
            if Arc::ptr_eq(&input.files, &read.input.files)
                && (read.moved || self.reports.observations.is_empty())
            {
                return self.finish_report(pool, e, read);
            }
            // Retry initial comparisons on today's keys. An update belongs
            // only to the newest saved row, never to the observation queue.
            retry = read.moved;
        }
        let moved = !self.reports.observations.is_empty();
        let (head, before, revisit) = if let Some(head) = self.reports.observations.front() {
            let revisit = self
                .reports
                .reports
                .iter()
                .find(|r| r["commit"] == head.as_str());
            if let Some(report) = revisit
                && self.releases.lock().unwrap().is_empty()
            {
                return self
                    .reports
                    .save(pool, e.worktree(), &head.clone(), report.clone());
            }
            if revisit.is_none() && !retry {
                e.commit_moment();
            }
            (head, self.reports.seen.as_deref(), revisit.cloned())
        } else {
            let Some(head) = input
                .head
                .as_ref()
                .filter(|h| Some(*h) == self.reports.seen.as_ref())
            else {
                return Ok(());
            };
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
            if !explicit && self.reports.checked == Some(stamp) {
                return Ok(());
            }
            self.reports.checked = Some(stamp);
            if !tests::ended(e, &newest["waiting"]["tests"])
                || !lint::ended(pool, &input, e.worktree(), newest, self.lint.status()?)
            {
                return Ok(());
            }
            (head, newest["from"].as_str(), None)
        };
        let scratch = pool.scratch.clone();
        let captured = input.clone();
        let target = head.clone();
        let from = before.map(str::to_owned);
        let job = thread::Builder::new()
            .name("commit-git".into())
            .spawn(move || Side::read(&scratch, &captured, &target, from.as_deref()))?;
        self.reports.pending = Some(Preparation {
            head: head.clone(),
            input,
            before: before.map(str::to_owned),
            moved,
            revisit,
            at: epoch()?,
            job,
        });
        Ok(())
    }

    /// The first comparison of this HEAD can still request a commit-group
    /// file. A saved decision (including no matches or a Git failure) ends
    /// this interval. Follow-up reads of an existing report never request.
    pub(in crate::registration) fn selecting(&self, e: &WorktreeEngine) -> bool {
        self.reports
            .observations
            .back()
            .is_some_and(|head| e.ledger().head().and_then(|h| h.head.as_ref()) == Some(head))
    }

    /// Nothing is left to find out for a report of `head`. It comes, or there
    /// is none as long as a rebase goes on.
    pub(in crate::registration) fn has_looked_at(
        &self,
        root: &std::path::Path,
        head: &str,
    ) -> bool {
        self.reports.last_look() == Some(head) || rebasing(root)
    }

    pub(in crate::registration) fn preparing(&self) -> bool {
        !self.reports.observations.is_empty()
            || self.reports.pending.is_some()
            || self.reports.saving.is_some()
    }

    fn finish_report(
        &mut self,
        pool: &Pool,
        e: &mut WorktreeEngine,
        read: Preparation,
    ) -> io::Result<()> {
        let Preparation {
            head,
            input,
            before,
            moved,
            revisit,
            at,
            job,
        } = read;
        let result = job
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("commit Git reader failed")));
        let input = input.as_ref();
        let head = head.as_str();
        if let Some(saved) = revisit {
            // The report is reusable, not the previous HEAD's release proof.
            // A failed comparison leaves the work unproven and the report intact.
            if let Ok(mut side) = result {
                side.finish(e);
                let pending = {
                    let mut releases = self.releases.lock().unwrap();
                    releases.revalidate(input)?;
                    releases.merge(head, &side, vec![])
                };
                if pending && input.head.as_deref() == Some(head) {
                    self.lint.replace(self.last.clone());
                }
            }
            return self.reports.save(pool, e.worktree(), head, saved);
        }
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
            if let Some(lint) = lint::tally(
                pool,
                input,
                e.worktree(),
                &side,
                listed,
                moved,
                self.lint.status()?,
            ) {
                entry.insert("lint", lint.counts);
                lint_wait = lint.waiting;
                if moved {
                    let pending = self
                        .releases
                        .lock()
                        .unwrap()
                        .merge(head, &side, lint.releases);
                    if pending && input.head.as_deref() == Some(head) {
                        self.lint.replace(self.last.clone());
                    }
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
