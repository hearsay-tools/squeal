use super::*;
use crate::{
    journal::queue::{Request, Step},
    writer::{Job, Priority},
};
use rusqlite::OptionalExtension;
use squeal_json::to_string;

const COMMIT_REPORTS_KEPT: usize = 20;

pub(super) struct Saving {
    head: String,
    rows: Vec<Value>,
    request: Request<()>,
}

impl Reports {
    pub(in crate::registration::analysis) fn load(owner: &Owner) -> io::Result<Self> {
        let id = &owner.id;
        let (seen, seeded, reports) = writer::snapshot(
            &owner.pool.scratch,
            StoreKind::Main,
            |tx| {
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
                Ok((
                    seen,
                    seeded,
                    row["reports"].as_array().cloned().unwrap_or_default(),
                ))
            },
        )?;
        let published = owner.mail.seen();
        if seeded {
            published.publish(&seen);
        }
        Ok(Self {
            published,
            pending: None,
            saving: None,
            seen,
            seeded,
            reports,
            observations: VecDeque::new(),
            staged: None,
            checked: None,
        })
    }
    pub(in crate::registration::analysis) fn seed(&mut self, head: Option<String>) {
        if !self.seeded {
            self.published.publish(&head);
            self.seen = head;
            self.seeded = true;
        }
    }
    pub(super) fn save(
        &mut self,
        pool: &Pool,
        id: &str,
        head: &str,
        entry: Value,
    ) -> io::Result<()> {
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
        let request = Request::new(Job::new(id.to_owned(), Priority::Ledger, move |tx| {
            tx.execute(
                "INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)",
                (&key, &value),
            )?;
            Ok(())
        }));
        self.saving = Some(Saving {
            head: head.to_owned(),
            rows,
            request,
        });
        self.poll(pool)
    }

    // Keep the owner available for other commands under writer contention.
    // Publish the last look to hooks only after this root's acknowledgement.
    pub(super) fn poll(&mut self, pool: &Pool) -> io::Result<()> {
        let Some(mut saving) = self.saving.take() else {
            return Ok(());
        };
        match saving.request.poll(&pool.writer)? {
            Step::Pending(request) => {
                saving.request = request;
                self.saving = Some(saving);
            }
            Step::Committed(()) => {
                self.checked = None;
                if self.observations.front() == Some(&saving.head) {
                    self.observations.pop_front();
                }
                self.seen = Some(saving.head);
                self.published.publish(&self.seen);
                self.reports = saving.rows;
            }
        }
        Ok(())
    }
}
