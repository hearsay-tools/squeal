//! Spec 019 D5. One report decision per acknowledged, non-watch HEAD.
//! Keep the last look separate from the ledger (watch batches see rebase steps).
pub(super) mod lint;
mod tests;
mod tree;
use super::*;
use crate::{
    journal::queue::Request,
    registration::Pool,
    writer::{Job, Priority},
};
use rusqlite::OptionalExtension;
use squeal_json::{Object, Value, object, parse, to_string};
use squeal_scheduler::Phase;
use std::time::Instant;
use tree::Side;

const COMMIT_REPORTS_KEPT: usize = 20;

pub(super) struct Reports {
    seen: Option<String>,
    published: Arc<Mutex<Option<String>>>,
    pending: Option<Preparation>,
    seeded: bool,
    reports: Vec<Value>,
    pub(super) reconcile: bool,
    pub(super) checked: Option<(u64, u64)>,
}

impl Reports {
    pub(super) fn load(owner: &Owner) -> io::Result<Self> {
        let id = &owner.id;
        writer::snapshot(&owner.pool.scratch, StoreKind::Main, |tx| {
            let get = |key: String| -> rusqlite::Result<Value> {
                Ok(tx
                    .query_row("SELECT value FROM meta WHERE key=?", [key], |r| {
                        r.get::<_, String>(0)
                    })
                    .optional()?
                    .and_then(|s| parse(&s).ok())
                    .unwrap_or(Value::Null))
            };
            let row = get(format!("commit-reports:{id}"))?;
            let moved = get(format!("head-move.{id}"))?;
            let latest = tx.query_row(
                "SELECT number,head FROM revisions WHERE worktree_id=? ORDER BY number DESC LIMIT 1",
                [id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?)),
            ).optional()?;
            let seeded = latest.is_some()
                || moved["revision"].as_i64().is_some()
                || row["seen"].as_str().is_some();
            let seen = if let Some(head) = row["seen"].as_str() {
                Some(head.to_owned())
            } else if moved["revision"].as_i64() >= Some(latest.as_ref().map_or(0, |r| r.0)) {
                moved["head"].as_str().map(str::to_owned)
            } else {
                latest.and_then(|r| r.1)
            };
            let published = owner.mail.seen();
            published.lock().unwrap().clone_from(&seen);
            Ok(Self {
                published,
                pending: None,
                seen,
                seeded,
                reports: row["reports"].as_array().cloned().unwrap_or_default(),
                reconcile: false,
                checked: None,
            })
        })
    }
    pub(super) fn seed(&mut self, head: Option<String>) {
        if !self.seeded {
            self.published.lock().unwrap().clone_from(&head);
            self.seen = head;
            self.seeded = true;
        }
    }
    fn save(&mut self, pool: &Pool, id: &str, head: &str, entry: Value) -> io::Result<()> {
        let mut rows = vec![entry];
        for report in self
            .reports
            .iter()
            .filter(|r| r["commit"] != head)
            .take(COMMIT_REPORTS_KEPT - 1)
        {
            if let Some(o) = report.as_object() {
                rows.push(Value::Object(
                    o.iter()
                        .filter(|(k, _)| *k != "waiting")
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect(),
                ));
            }
        }
        let value = to_string(&object! {"seen"=>head,"reports"=>rows.clone()});
        let key = format!("commit-reports:{id}");
        Request::new(Job::new(id.to_owned(), Priority::Ledger, move |tx| {
            tx.execute(
                "INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)",
                (&key, &value),
            )?;
            Ok(())
        }))
        .wait(&pool.writer)?;
        self.checked = None;
        self.seen = Some(head.to_owned());
        self.published.lock().unwrap().clone_from(&self.seen);
        self.reports = rows;
        Ok(())
    }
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
        if self.dirty || self.held || !e.control().ready || e.control().quiet {
            return Ok(());
        }
        let Some(input) = self.last.clone() else {
            return Ok(());
        };
        let Some(head) = input.head.as_deref() else {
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
        let moved = self.reports.seen.as_deref() != Some(head);
        let pass = std::mem::take(&mut self.reports.reconcile) || explicit;
        let before = if moved {
            if !pass {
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
        self.reports.pending.is_some()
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
                    let mut next = input.clone();
                    next.releases = Arc::new(lint.releases);
                    self.lint.replace(Some(Arc::new(next)));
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
