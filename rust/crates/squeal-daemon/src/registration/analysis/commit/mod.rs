//! Spec 019 D5. One report decision per acknowledged, non-watch HEAD.
//! Keep the last look separate from the ledger (watch batches see rebase steps).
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
    seeded: bool,
    reports: Vec<Value>,
    pub(super) reconcile: bool,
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
            let latest=tx.query_row("SELECT number,head FROM revisions WHERE worktree_id=? ORDER BY number DESC LIMIT 1",[id],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,Option<String>>(1)?))).optional()?;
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
            Ok(Self {
                seen,
                seeded,
                reports: row["reports"].as_array().cloned().unwrap_or_default(),
                reconcile: false,
            })
        })
    }
    pub(super) fn seed(&mut self, head: Option<String>) {
        if !self.seeded {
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
        self.seen = Some(head.to_owned());
        self.reports = rows;
        Ok(())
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
        let Some(input) = self.last.as_ref() else {
            return Ok(());
        };
        let Some(head) = input.head.as_deref() else {
            return Ok(());
        };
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
            if !tests::ended(e, &newest["waiting"]["tests"]) {
                return Ok(());
            }
            newest["from"].as_str()
        };
        let mut entry = Object::new();
        entry.insert("commit", head);
        entry.insert("revision", input.revision);
        entry.insert("at", epoch()?);
        let result = Side::read(pool, input, e, head, before).and_then(|side| {
            let (counts, waiting) = tests::tally(pool, input, e, &self.walks, &side, moved)?;
            if let Some(from) = before {
                entry.insert("from", from);
            }
            entry.insert("tests", counts);
            if !moved {
                entry.insert("updated", true);
            } else if !waiting.is_empty() {
                entry.insert(
                    "waiting",
                    object! {"tests"=>waiting,"lint"=>Value::Array(vec![])},
                );
            }
            Ok(())
        });
        if let Err(error) = result {
            entry.insert("failed", error.to_string());
        }
        self.reports.save(pool, e.worktree(), head, entry.into())
    }
}
