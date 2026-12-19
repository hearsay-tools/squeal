//! v1 checkpoint.<worktree> progress. A joined fast lane loses its separate
//! remaining set on handoff and finishes with its owner (004 D2).
use super::*;
use crate::writer::{self, Job, Priority};
use rusqlite::OptionalExtension;
use squeal_json::{Value, object, parse, to_string};
use squeal_store::StoreKind;
use std::collections::HashSet;

pub(super) struct Debt {
    raw: String,
    id: String,
    joined: Vec<String>,
    fast: bool,
    remaining: HashSet<TestFileRef>,
    strict: HashSet<TestFileRef>,
}

impl Tracker {
    pub fn load(&mut self, owner: &Owner) -> io::Result<()> {
        let wt = &owner.id;
        self.debt = writer::snapshot(&owner.pool.scratch, StoreKind::Main, |tx| {
            let raw: Option<String> = tx
                .query_row(
                    "SELECT value FROM meta WHERE key=? AND value LIKE '{%'",
                    [format!("checkpoint.{wt}")],
                    |row| row.get(0),
                )
                .optional()?;
            let Some(raw) = raw else { return Ok(None) };
            let Ok(progress) = parse(&raw) else {
                return Ok(None);
            };
            let owed = &progress["owed"];
            let Some(ids) = owed["ids"].as_array() else {
                return Ok(None);
            };
            let refs = |name: &str| {
                owed[name]
                    .as_array()?
                    .iter()
                    .map(TestFileRef::from_json)
                    .collect::<Option<HashSet<_>>>()
            };
            let (Some(remaining), Some(strict)) = (refs("remaining"), refs("strict")) else {
                return Ok(None);
            };
            let mut query = tx.prepare(
                "SELECT EXISTS(SELECT 1 FROM meta m, json_each(m.value) j
                 WHERE m.key='checkpoint-lanes.'||c.worktree_id AND j.key=c.id AND j.value='fast')
                 FROM checkpoints c WHERE c.worktree_id=? AND c.id=?
                 AND c.kind='run-all' AND c.end_state IS NULL",
            )?;
            let mut records = vec![];
            for id in ids.iter().filter_map(Value::as_str) {
                if let Some(fast) = query
                    .query_row((wt, id), |r| r.get::<_, bool>(0))
                    .optional()?
                {
                    records.push((id.to_owned(), fast));
                }
            }
            let mut records = records.into_iter();
            let Some((id, fast)) = records.next() else {
                return Ok(None);
            };
            Ok(Some(Debt {
                raw,
                id,
                fast,
                joined: records.map(|(id, _)| id).collect(),
                remaining,
                strict,
            }))
        })?;
        Ok(())
    }

    pub(super) fn resume(&mut self, owner: &Owner, e: &WorktreeEngine) {
        if self.debt.is_none() {
            return;
        }
        let view = e.status_view();
        let c = view.control();
        if !c.ready || c.quiet || c.running || e.tentative_inventory() || view.omitted() != Some(0)
        {
            return;
        }
        let debt = self.debt.take().unwrap();
        let mut active = Active {
            id: debt.id,
            joined: debt.joined,
            fast: debt.fast,
            revision: c.revision,
            withdrawals: view.withdrawals() as i64,
            force: None,
            queue: vec![],
            selected: HashMap::new(),
            dirty: true,
        };
        for row in view.file_details() {
            if active.fast && !row.owner.is_some_and(|g| g.name == "tests") {
                continue;
            }
            let f = row.file;
            let file = TestFileRef::new(f.project, f.path);
            let strict = debt.remaining.contains(&file) && debt.strict.contains(&file);
            let requested = strict || (debt.remaining.contains(&file) && !current(&f));
            if requested {
                active.queue.push(file.clone());
            }
            active.selected.insert(
                file,
                Input {
                    key: f.key.into(),
                    requested,
                    strict,
                    run: None,
                },
            );
        }
        // Consume once before dispatch. A rollback must not schedule work.
        let key = format!("checkpoint.{}", owner.id);
        let take = Job::new(owner.id.clone(), Priority::Ledger, move |tx| {
            if tx.execute(
                "UPDATE meta SET value='' WHERE key=? AND value=?",
                (&key, &debt.raw),
            )? != 1
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
            Ok(())
        });
        self.owner = Slot::Opening(active, Request::new(take), None);
    }

    pub fn stop(self, owner: &Owner) -> io::Result<()> {
        let mut children = Vec::with_capacity(self.children.len());
        for child in self.children {
            if let Some(active) = child.drain(owner)? {
                children.push(active);
            }
        }
        let Some(mut active) = self.owner.drain(owner)? else {
            for child in children {
                store::finish(owner, child, "abandoned")?.wait(&owner.pool.writer)?;
            }
            return Ok(());
        };
        for child in children {
            active.joined.push(child.id);
        }
        let wt = owner.id.clone();
        let save = Job::new(wt.clone(), Priority::Ledger, move |tx| {
            let (revision, started): (i64, i64) = tx.query_row(
                "SELECT revision,started_at FROM checkpoints
                 WHERE id=? AND worktree_id=? AND end_state IS NULL",
                (&active.id, &wt),
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let mut remaining = vec![];
            let mut strict = vec![];
            // capture() precedes commit. Only a durable owning run counts.
            let mut ran =
                tx.prepare("SELECT 1 FROM runs WHERE id=? AND checkpoint_id=? AND worktree_id=?")?;
            for file in &active.queue {
                let input = &active.selected[file];
                if let Some(run) = &input.run
                    && ran.exists((run, &active.id, &wt))?
                {
                    continue;
                }
                remaining.push(file.json());
                if input.strict {
                    strict.push(file.json());
                }
            }
            let ids: Vec<_> = std::iter::once(&active.id).chain(&active.joined).collect();
            let progress = object! {
                "id"=>&active.id, "kind"=>"run-all", "revision"=>revision, "startedAt"=>started,
                "done"=>(active.queue.len()-remaining.len()) as i64, "total"=>active.queue.len() as i64,
                "owed"=>object! {
                    "ids"=>Value::from(ids), "remaining"=>Value::Array(remaining),
                    "strict"=>Value::Array(strict)
                }
            };
            tx.execute(
                "INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)",
                (format!("checkpoint.{wt}"), to_string(&progress)),
            )?;
            Ok(())
        });
        Request::new(save).wait(&owner.pool.writer)
    }
}
