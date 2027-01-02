//! v1 checkpoint.<worktree> progress. A joined fast lane loses its separate
//! remaining set on handoff and finishes with its owner (004 D2).
//!
//! `owed.selection` is what the next daemon needs to prove that it resumes the
//! same selection: a digest of the lane, the settings and each covered file at
//! its key, and the runs a forced request already has. Absent (an older daemon
//! or TypeScript wrote the value) or different means abandoned, never completed.
use super::*;
use crate::writer::{self, Job, Priority};
use rusqlite::OptionalExtension;
use squeal_json::{Value, object, parse, to_string};
use squeal_keys::digest::sha256_text;
use squeal_store::StoreKind;
use std::collections::HashSet;

pub(super) struct Debt {
    raw: String,
    id: String,
    joined: Vec<String>,
    fast: bool,
    remaining: HashSet<TestFileRef>,
    original: Option<Original>,
}

struct Original {
    digest: String,
    forced: bool,
    ran: HashMap<TestFileRef, String>,
}

impl Original {
    fn read(v: &Value) -> Option<Self> {
        let ran = v["ran"].as_array()?.iter();
        Some(Self {
            digest: v["digest"].as_str()?.to_owned(),
            forced: v["forced"].as_bool()?,
            ran: ran
                .map(|r| Some((TestFileRef::from_json(r)?, r["run"].as_str()?.to_owned())))
                .collect::<Option<_>>()?,
        })
    }
}

impl Active {
    /// Names the whole selection: any other set, key, setting or lane differs.
    fn digest(&self) -> String {
        let mut files: Vec<_> = self
            .selected
            .iter()
            .map(|(f, input)| [&f.project, &f.path, &input.key])
            .collect();
        files.sort();
        let files = files
            .into_iter()
            .map(|f| Value::Array(f.into_iter().map(|s| s.as_str().into()).collect()))
            .collect();
        let settings = Value::Object(self.policy.policy.clone());
        sha256_text(&to_string(&Value::Array(vec![
            self.fast.into(),
            settings,
            Value::Array(files),
        ])))
    }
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
            let (Some(remaining), Some(_)) = (refs("remaining"), refs("strict")) else {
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
            // The selection is the first row's. A joined lane cannot stand in for it.
            let original = Original::read(&owed["selection"]).filter(|_| ids[0] == id.as_str());
            Ok(Some(Debt {
                raw,
                id,
                fast,
                joined: records.map(|(id, _)| id).collect(),
                remaining,
                original,
            }))
        })?;
        Ok(())
    }

    /// The one place that rebuilds a selection. It is taken from the published
    /// inventory, so it may run or complete only when proven to be the original.
    pub(super) fn resume(&mut self, owner: &Owner, e: &WorktreeEngine) -> io::Result<()> {
        if self.debt.is_none() {
            return Ok(());
        }
        let view = e.status_view();
        let c = view.control();
        // 003-52: no runner is left, so no inventory comes to take it up from.
        // The empty selection is not the original, and the request ends.
        let unlisted = c.awaiting_install || e.listing_failures() > 0 && c.problem.is_some();
        if !unlisted
            && (!c.ready
                || c.quiet
                || c.running
                || e.tentative_inventory()
                || view.omitted().is_none()
                || view.file_details().any(|row| stale(&row)))
        {
            return Ok(());
        }
        let debt = self.debt.take().unwrap();
        let mut active = Active {
            id: debt.id,
            joined: debt.joined,
            fast: debt.fast,
            revision: c.revision,
            withdrawals: view.withdrawals() as i64,
            since: c.revision,
            policy: view.policy(),
            force: None,
            queue: vec![],
            selected: HashMap::new(),
            dirty: true,
            asks: vec![],
            confirms: false,
            folders: FolderWait::default(),
            look_at: None,
            warmup: None,
        };
        let forced = debt.original.as_ref().is_some_and(|o| o.forced);
        let mut ran = debt.original.as_ref().map(|o| o.ran.clone());
        let mut proven = !c.awaiting_install;
        for row in view.file_details() {
            if active.fast && !row.owner.is_some_and(|g| g.name == "tests") {
                continue;
            }
            let f = row.file;
            let file = TestFileRef::new(f.project, f.path);
            let left = debt.remaining.contains(&file);
            let requested = left && (forced || !(f.rests || current(&f)));
            let run = ran.as_mut().and_then(|ran| ran.remove(&file));
            // Each forced file has its run for this request, or still gets it.
            proven &= !forced || left != run.is_some();
            if requested {
                active.queue.push(file.clone());
            }
            active.selected.insert(
                file,
                Input {
                    requested,
                    unknown: f.rests && !forced,
                    run,
                    ..Input::new(&f, forced)
                },
            );
        }
        proven &= debt.original.is_some_and(|o| o.digest == active.digest());
        // Consume once before dispatch. A rollback must not schedule work.
        let key = format!("checkpoint.{}", owner.id);
        if !proven {
            let (wt, at) = (owner.id.clone(), epoch()?);
            let ids: Vec<_> = [&active.id]
                .into_iter()
                .chain(&active.joined)
                .cloned()
                .collect();
            let end = Job::new(owner.id.clone(), Priority::Ledger, move |tx| {
                consume(tx, &key, &debt.raw)?;
                store::close(tx, &wt, &ids, at, "abandoned", None)?;
                Ok(true)
            })
            .no_observations();
            self.owner = Slot::Closing(active, Request::new(end));
            return Ok(());
        }
        let take = Job::new(owner.id.clone(), Priority::Ledger, move |tx| {
            consume(tx, &key, &debt.raw)
        })
        .no_observations();
        self.owner = Slot::Opening(active, Request::new(take), None);
        Ok(())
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
                store::finish(&owner.id, &child, "abandoned")?.wait(&owner.pool.writer)?;
            }
            return Ok(());
        };
        for child in children {
            active.joined.push(child.id);
        }
        let wt = owner.id.clone();
        // As selected, also when what moved since was never looked at.
        let digest = active.digest();
        let forced = active.forced();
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
            // Also those of an earlier daemon: a resumed queue no longer lists them.
            let mut done = vec![];
            for (file, input) in active.selected.iter().filter(|(_, i)| i.strict) {
                if let Some(run) = &input.run
                    && ran.exists((run, &active.id, &wt))?
                {
                    done.push(object! {
                        "project"=>&file.project, "path"=>&file.path, "run"=>run
                    });
                }
            }
            let ids: Vec<_> = std::iter::once(&active.id).chain(&active.joined).collect();
            let progress = object! {
                "id"=>&active.id, "kind"=>"run-all", "revision"=>revision, "startedAt"=>started,
                "done"=>(active.queue.len()-remaining.len()) as i64, "total"=>active.queue.len() as i64,
                "owed"=>object! {
                    "ids"=>Value::from(ids), "remaining"=>Value::Array(remaining),
                    "strict"=>Value::Array(strict),
                    "selection"=>object! {
                        "digest"=>&digest, "forced"=>forced, "ran"=>Value::Array(done)
                    }
                }
            };
            tx.execute(
                "INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)",
                (format!("checkpoint.{wt}"), to_string(&progress)),
            )?;
            Ok(())
        })
        .no_observations();
        Request::new(save).wait(&owner.pool.writer)
    }
}

fn consume(tx: &rusqlite::Transaction<'_>, key: &str, raw: &str) -> rusqlite::Result<()> {
    let sql = "UPDATE meta SET value='' WHERE key=? AND value=?";
    if tx.execute(sql, (key, raw))? != 1 {
        return Err(rusqlite::Error::InvalidQuery);
    }
    Ok(())
}
