//! What no worktree uses and what is older than `store.retentionDays`, by the
//! stable's rules (`src/core/store/prune-rules.ts`). A walk reads the keys of a
//! table in pages, asks for each whether it is due, and asks again under the
//! lock of the write that takes it.
use super::{Cleaner, HOUR, Stopped, removal};
use crate::{
    results::remote,
    service::hooks,
    writer::{Effect, Job, Priority, snapshot_unless},
};
use removal::{HOLD, ROWS};
use rules::*;
use rusqlite::{Result, Transaction, types::Value as Cell};
use squeal_code_pass::store::{PART_REFRESH, part_ids};
use squeal_json::{Value, parse};
use squeal_policy::load_bounded_policy;
use squeal_store::StoreKind::{self, Code, Main};
use std::{
    collections::HashSet,
    fs, io,
    path::Path,
    sync::{Arc, atomic::Ordering::Relaxed},
    time::{Duration, Instant, UNIX_EPOCH},
};

mod rules;
pub(super) use self::rules::PAGE;

/// Keys of a read that gave way again and again.
const LEAST: usize = 8;
const DAY: i64 = 24 * HOUR.as_millis() as i64;

/// For the next write. The rows of old results lie all over the file, so the
/// commit can cost more than the deletes, which end after `HOLD` themselves.
fn most(now: usize, took: Duration) -> usize {
    let next = if took > HOLD { now / 2 } else { now * 2 };
    next.clamp(ROWS / 4, ROWS)
}

/// The longest time of all registered worktrees whose settings can be read.
fn retention(cleaner: &Cleaner<'_>) -> io::Result<Option<f64>> {
    let mut longest = None::<f64>;
    for worktree in removal::registered(&cleaner.service.scratch)? {
        cleaner.going()?;
        let Ok(loaded) = load_bounded_policy(Path::new(&worktree.root)) else {
            continue;
        };
        let days = loaded
            .policy
            .get("store")
            .and_then(|s| match s["retentionDays"] {
                Value::Int(n) => Some(n as f64),
                Value::Real(n) => Some(n),
                _ => None,
            });
        longest = longest.into_iter().chain(days).reduce(f64::max);
    }
    Ok(longest)
}

impl Cleaner<'_> {
    pub(super) fn age(&mut self) -> io::Result<()> {
        let scratch = &self.service.scratch;
        let now = hooks::now().map_err(|_| io::Error::other("clock"))?;
        let Some(days) = retention(self)? else {
            return Ok(());
        };
        let cutoff = now.saturating_sub((days * DAY as f64) as i64);
        let all = |_: &mut Self, _: &mut Vec<Key>| Ok(());
        self.walk(&RESULTS, cutoff, all)?;
        let named = self.named(cutoff)?;
        for rule in [&TEXTS, &RUNS] {
            self.walk(rule, cutoff, |_, due| {
                due.retain(|key| !matches!(&key[0], Cell::Text(id) if named.contains(id)));
                Ok(())
            })?;
        }
        for rule in [&CHECKPOINTS, &CHECKS, &IMPORTS, &COUNTS] {
            self.walk(rule, cutoff, all)?;
        }
        self.walk(&COVERAGE, cutoff, |cleaner, due| {
            // Of an old record: a new result at its key writes a new record.
            let used = cleaner.read(Main, |tx, _| {
                let mut find = tx.prepare("SELECT 1 FROM results WHERE key=? LIMIT 1")?;
                due.iter()
                    .map(|key| find.exists([&key[0]]))
                    .collect::<Result<Vec<_>>>()
            })?;
            let mut used = used.into_iter();
            due.retain(|_| used.next() == Some(false));
            Ok(())
        })?;
        let parts = self.listed(cutoff)?;
        self.walk(&PARTS, cutoff, |_, due| {
            due.retain(|key| !matches!(key[0], Cell::Integer(id) if parts.contains(&id)));
            Ok(())
        })?;
        for rule in [&CODE_CHECKS, &LINT_RESULTS, &LINT_CHECKS] {
            self.walk(rule, cutoff, all)?;
        }
        let store = scratch.database(Main)?;
        self.logs(&store.with_file_name("runs"), cutoff.min(now - DAY))
    }

    fn walk(
        &mut self,
        rule: &'static Rule,
        cutoff: i64,
        mut spare: impl FnMut(&mut Self, &mut Vec<Key>) -> io::Result<()>,
    ) -> io::Result<()> {
        if !self.claim()? {
            return Err(Stopped.into());
        }
        let (mut last, mut rows) = (None, ROWS);
        loop {
            let read = |tx: &Transaction<'_>, most| rule.page(tx, last.as_ref(), cutoff, most);
            let [mut keys, mut due] = self.read(rule.kind, read)?;
            spare(self, &mut due)?;
            let (due, mut from) = (Arc::new(due), 0);
            while from < due.len() {
                self.moment()?;
                let (start, keys) = (Instant::now(), due.clone());
                let take = move |tx: &Transaction<'_>| rule.take(tx, &keys[from..], cutoff, rows);
                let job = Job::new("cleaner", Priority::Prune, take);
                let (done, logs) = self.write(rule.kind, job.declared(Effect::no_result))?;
                from += done;
                rows = most(rows, start.elapsed());
                self.pause(start)?;
                if !logs.is_empty() {
                    // A removed run does not have the orphan log's one-day grace.
                    let store = self.service.scratch.database(Main)?;
                    for id in logs {
                        self.going()?;
                        remove_log(&store.with_file_name("runs"), &id)?;
                    }
                }
            }
            last = keys.pop();
            if last.is_none() {
                return Ok(());
            }
        }
    }

    /// Of so many keys. On a slow disk a page can take longer than the time
    /// between two edits, so it comes back smaller after one that gave way.
    pub(super) fn read<T>(
        &mut self,
        kind: StoreKind,
        mut read: impl FnMut(&Transaction<'_>, usize) -> Result<T>,
    ) -> io::Result<T> {
        loop {
            self.moment()?;
            self.way.edit.store(false, Relaxed);
            let start = Instant::now();
            let (way, beside) = (self.way.clone(), self.beside());
            let halt = move || way.stop.load(Relaxed) || !beside && way.edit.load(Relaxed);
            let page = self.page;
            let found = snapshot_unless(&self.service.scratch, kind, halt, |tx| read(tx, page));
            self.pause(start)?;
            match found {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {
                    self.page = (page / 2).max(LEAST);
                }
                found => {
                    self.page = (page * 2).min(PAGE);
                    return found;
                }
            }
        }
    }

    /// The runs and failure texts that something other than a result names. Of
    /// those lists, what is too old or of no worktree goes.
    fn named(&mut self, cutoff: i64) -> io::Result<HashSet<String>> {
        self.moment()?;
        let job = Job::new("cleaner", Priority::Prune, move |tx| lists(tx, cutoff));
        let mut names = self.write(Main, job.declared(Effect::no_result))?;
        // A worktree does not trust its own result without the row of its run.
        let mut last = "dev.results.".to_owned();
        loop {
            let found = self.read(Main, |tx, most| {
                tx.prepare(&format!(
                    "SELECT key,value FROM meta WHERE key>? AND key<'dev.results/'
                    ORDER BY key LIMIT {most}"
                ))?
                .query_map([&last], |r| Ok((r.get(0)?, r.get::<_, String>(1)?)))?
                .collect::<Result<Vec<_>>>()
            })?;
            for (_, value) in &found {
                let body = value.split_once(':').and_then(|(_, body)| parse(body).ok());
                names.extend(body.and_then(|b| b["run"].as_str().map(str::to_owned)));
            }
            match found.into_iter().next_back() {
                Some((key, _)) => last = key,
                None => return Ok(names),
            }
        }
    }

    /// The parts of source that the old coverage records left list. A newer
    /// record moved the time of its parts up when it was written.
    fn listed(&mut self, cutoff: i64) -> io::Result<HashSet<i64>> {
        let mut parts = HashSet::new();
        let mut last = (String::new(), 0i64);
        loop {
            let found = self.read(Code, |tx, most| {
                let mut query = tx.prepare(&format!(
                    "SELECT result_key,provider_version,record FROM coverage
                    WHERE (result_key,provider_version)>(?,?) AND +recorded_at<?
                    ORDER BY result_key,provider_version LIMIT {}",
                    most.min(64)
                ))?;
                let bound = cutoff.saturating_add(PART_REFRESH);
                let mut rows = query.query((&last.0, last.1, bound))?;
                let mut end = None;
                while let Some(row) = rows.next()? {
                    end = Some((row.get(0)?, row.get(1)?));
                    parts.extend(part_ids(row.get_ref(2)?.as_blob()?));
                }
                Ok(end)
            })?;
            match found {
                Some(key) => last = key,
                None => return Ok(parts),
            }
        }
    }

    /// Folders of `runs/` that no run has any more, those of `squeal code`
    /// gates with them.
    fn logs(&mut self, runs: &Path, before: i64) -> io::Result<()> {
        if !runs.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            return Ok(());
        }
        let mut old = vec![];
        for entry in fs::read_dir(runs).into_iter().flatten() {
            self.going()?;
            let entry = entry?;
            let Ok(at) = entry.metadata().and_then(|m| m.modified()) else {
                continue;
            };
            let age = at
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis();
            if entry.file_type()?.is_dir() && (age as i64) < before {
                old.push(entry);
            }
        }
        let run = "SELECT 1 FROM runs WHERE id=?";
        for entry in old {
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if !self.read(Main, |tx, _| tx.prepare(run)?.exists([&name]))? {
                remove_log(runs, name)?;
            }
        }
        Ok(())
    }
}

// Never take a path from runs.log_dir, or follow a replaced runs directory.
fn remove_log(runs: &Path, id: &str) -> io::Result<()> {
    if matches!(id, "" | "." | "..") || id.contains('/') {
        return Ok(());
    }
    let path = runs.join(id);
    if runs.symlink_metadata().is_ok_and(|m| m.is_dir())
        && path.symlink_metadata().is_ok_and(|m| m.is_dir())
    {
        fs::remove_dir_all(path)?;
    }
    Ok(())
}

fn lists(tx: &Transaction<'_>, cutoff: i64) -> Result<HashSet<String>> {
    let mut names = HashSet::new();
    let mut live = tx.prepare("SELECT 1 FROM worktrees WHERE id=?")?;
    for key in ["replaced-failures", "unknown-runs"] {
        let Some(Value::Array(mut all)) = remote::read(tx, key)? else {
            continue;
        };
        let before = all.len();
        let mut kept = vec![];
        for entry in all.drain(..) {
            let keep = match entry["worktreeId"].as_str() {
                Some(id) if key == "unknown-runs" => live.exists([id])?,
                _ => (entry["provenance"]["recordedAt"].as_i64()).is_none_or(|at| at >= cutoff),
            };
            if keep {
                let ids = [
                    &entry["runId"],
                    &entry["provenance"]["runId"],
                    &entry["failureId"],
                ];
                names.extend(ids.iter().filter_map(|v| v.as_str().map(str::to_owned)));
                kept.push(entry);
            }
        }
        if kept.len() < before {
            remote::put(tx, key, Value::Array(kept))?;
        }
    }
    Ok(names)
}

#[cfg(test)]
#[path = "../../../tests/service/cleaner/aging.rs"]
mod tests;
