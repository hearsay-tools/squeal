//! Whether a tool hook without news of tests has nothing else to say or mark:
//! `delivery` and `warning`, answered from the store alone (032-577). Quiet
//! marks nothing, so a wrong doubt costs one ordinary read. Each part names
//! what it stands for; tests/hook_read/quiet.rs compares them.
use super::timing::Measurement;
use super::*;
use squeal_presence::DaemonView;
use squeal_store::failed_runners::{FailedRunner, FailedRunners};
use states::lanes::LaneReads;
use std::collections::HashMap;

/// Said by this age where nothing was measured: `header::late`.
const LATE_MS: f64 = 60_000.;

pub(crate) struct Quiet {
    pub revision: i64,
    /// The report of a commit is owed. Only an engine that answers tells it.
    pub commit: bool,
    /// The engine lists the test files, of this revision or of an edit that is
    /// not recorded yet. Before that ends it answers no hook, so no hook tells
    /// of others, and none can say which edit no test reads.
    pub refining: bool,
    /// Changed code that no test reads. It is news if it is still on the disk.
    pub uncovered: Vec<String>,
}

impl External {
    /// `busy`: the engine has work, of which only it knows
    /// the files.
    pub(crate) fn quiet(
        &self,
        tx: &Transaction<'_>,
        pin: &Pin,
        edited: bool,
        busy: bool,
    ) -> Result<std::result::Result<Quiet, Doubt>> {
        let (s, id) = (&Snapshot::borrowed(tx, StoreKind::Main), &self.id);
        if pin.key().identity().worktree_id != *id
            || self.live.edit_down.is_some()
            || !plain(&self.live.header)
            || !plain(&self.live.news)
            || !header::already_told(
                &slot(tx, pin, Slot::Liveness)?,
                &object! {"state"=>"validating","notes"=>Vec::<Value>::new()},
            )
        {
            return Ok(Err("the state of the daemon"));
        }
        let holds = states::read_holds(s, id, self.live.started, self.at, self).map_err(store)?;
        let told = slot(tx, pin, Slot::Holds)?;
        // Settings that did not load at the last hook too are no news.
        let settings = self.settings_hold().map(|(id, _)| id);
        let failed = FailedRunners::read(s, id).map_err(store)?.runners;
        let failed: Vec<_> = failed.iter().map(FailedRunner::json).collect();
        if runners::Runners::read(&failed.into(), &told).changed {
            return Ok(Err("a runner that cannot list"));
        }
        let told = told.as_array().into_iter().flatten();
        let told = told.filter(|h| !runners::marked(h));
        if !holds.is_empty()
            || !told
                .map(|h| h["id"].as_js_str())
                .eq(settings.iter().map(Some))
        {
            return Ok(Err("a hold"));
        }
        let commit = match states::commit_line(s, id).map_err(store)? {
            Some(line) => commit_id(s, id, &line)?,
            None => None,
        };
        let commit =
            commit.is_some() && slot(tx, pin, Slot::Commit)?.as_js_str() != commit.as_ref();
        let latest = repos::latest_revision(s, id).map_err(store)?;
        let revision = latest.map_or(0, |r| r.number);
        let refined = s.meta(&format!("refined.{id}")).map_err(store)?;
        let refined = refined.and_then(|n| n.parse::<i64>().ok());
        let refining = !self.live.scanned || refined.is_some_and(|n| revision > n);
        if !refining && !self.edits_quiet(tx, pin, revision, busy)? {
            return Ok(Err("the edits of this session"));
        }
        let uncovered = if edited && !refining {
            self.uncovered(tx, pin)?
        } else {
            vec![]
        };
        Ok(Ok(Quiet {
            revision,
            commit,
            refining,
            uncovered,
        }))
    }

    /// `edits::Read::notes`: what became of the consumer's own edits.
    fn edits_quiet(&self, tx: &Transaction<'_>, pin: &Pin, rev: i64, busy: bool) -> Result<bool> {
        let (s, id) = (&Snapshot::borrowed(tx, StoreKind::Main), &self.id);
        let edits = slot(tx, pin, Slot::Edits)?;
        let Some(since) = edits["since"].as_i64().filter(|n| *n < rev) else {
            return Ok(true);
        };
        let Some(first) = edits::first(tx, pin, since)? else {
            return Ok(true);
        };
        let rekeyed = meta(s, "rekeyed.", id)?;
        if rekeyed.is_null() {
            return Ok(true);
        }
        let rekeyed = rekeyed.as_object().ok_or(Error::InvalidQuery)?;
        let row = repos::worktree(s, id).map_err(store)?;
        let lanes = LaneReads::new(s, id, row.as_ref());
        let mut keys = repos::test_file_keys(s, id).map_err(store)?;
        let at_edit = !self.policy.checks() || states::header::tests_at_edit(&self.policy, &keys);
        keys.retain(|k| k.key.is_some());
        let keys: HashMap<_, _> = keys.iter().map(|k| (k.id(), k)).collect();
        let mut counted = false;
        // As the store has it, and as the engine's work could make it.
        let (mut due, mut possible) = (vec![], vec![]);
        for (name, entry) in rekeyed.iter() {
            let Some(key) = name.as_str().and_then(|name| keys.get(name)) else {
                continue;
            };
            let Some(last) = entry[1].as_i64().filter(|n| *n >= first) else {
                continue;
            };
            let Some(from) = entry[0].as_i64() else {
                counted = true;
                continue;
            };
            if from > last || last > rev {
                return Err(Error::InvalidQuery);
            }
            let held = at_edit && self.held(s, &lanes, key, false)?;
            if !held {
                due.push((from.max(first), &key.test_file));
            }
            if !held || busy {
                counted = true;
                possible.push((from.max(first), &key.test_file));
            }
        }
        if counted && edits["said"].as_bool() != Some(true) {
            return Ok(false);
        }
        let late = slot(tx, pin, Slot::Late)?;
        if late.as_i64().is_some() {
            return Ok(!due.is_empty());
        }
        let after = since.max(late["ended"].as_i64().unwrap_or_default());
        for list in [&mut due, &mut possible] {
            list.retain(|(from, _)| *from > after);
        }
        let Some(oldest) = possible.iter().map(|(from, _)| *from).min() else {
            return Ok(true);
        };
        let Some(created) = edits::created(tx, id, oldest)? else {
            return Ok(true);
        };
        let age = self.at as f64 - created;
        let timing = Measurement::read(tx, id)?;
        let mut files = vec![];
        for (_, file) in &due {
            files.push(timing.bound(tx, file)?);
        }
        let bound = timing.timings().bound_ms(&files);
        Ok(!at_edit || age <= if bound == 0. { LATE_MS } else { bound })
    }

    /// `header::warning`: each once, and only where every walk is this
    /// worktree's. A walk names its paths as JSON strings, so a whole one needs
    /// no parse to be found, and one that is not found is a doubt. Each walk is
    /// passed once, however many files changed (032-1042).
    fn uncovered(&self, tx: &Transaction<'_>, pin: &Pin) -> Result<Vec<String>> {
        let policy = self.loaded.policy.get("delivery");
        if policy.is_none_or(|p| p["uncoveredEdits"].as_bool() != Some(true)) {
            return Ok(vec![]);
        }
        let told = slot(tx, pin, Slot::Uncovered)?;
        let mut paths = warning::untold(&told, &paths::changed(tx, pin)?.seen);
        if paths.is_empty() {
            return Ok(vec![]);
        }
        // Such a file is never told, so without this each later hook would pass
        // all walks for it. Asked anew each time, as an environment can change.
        let configuration = warning::environments(tx, &self.id)?;
        let Some(configuration) = configuration.into_iter().collect::<Option<Vec<_>>>() else {
            return Ok(vec![]);
        };
        let configuration: HashSet<_> = configuration.iter().flatten().collect();
        paths.retain(|path| !configuration.contains(&J::from(path)));
        let named = |path: &str| {
            let quoted = squeal_json::to_string(&Value::from(path));
            quoted[1..quoted.len() - 1].to_owned()
        };
        let paths: Vec<_> = paths.into_iter().map(|p| (named(&p), p)).collect();
        let mut left: HashSet<_> = paths.iter().map(|(name, _)| name.as_str()).collect();
        if left.is_empty() {
            return Ok(vec![]);
        }
        let mut q = tx.prepare(
            "SELECT k.path,t.closure_paths,k.key IS NOT NULL AND (t.updated_by=?1 OR p.key IS k.key)
             FROM test_file_keys k LEFT JOIN test_files t USING(project,path)
             LEFT JOIN main.test_file_keys p ON p.worktree_id=t.updated_by AND p.project=t.project AND p.path=t.path
             WHERE k.worktree_id=?1",
        )?;
        let mut rows = q.query([&self.id])?;
        let (mut listed, (mut bytes, mut count)) = (false, crate::sql_budget::HOOKS_READ);
        while let Some(row) = rows.next()? {
            listed = true;
            left.remove(named(row.get_ref(0)?.as_str()?).as_str());
            let walk = row.get_ref(1)?.as_str_or_null()?;
            let Some(walk) = walk.filter(|_| matches!(row.get(2), Ok(Some(true)))) else {
                return Ok(vec![]);
            };
            // Larger walks are not read whole: `hook_read::owner::durable`.
            let n = walk.matches("\",\"").count() + 1;
            if walk.len() > bytes || n > count {
                return Ok(vec![]);
            }
            (bytes, count) = (bytes - walk.len(), count - n);
            // A quote inside a name has a backslash before it, so this never
            // cuts a name.
            let names = walk.strip_prefix("[\"").and_then(|w| w.strip_suffix("\"]"));
            for name in names.into_iter().flat_map(|names| names.split("\",\"")) {
                left.remove(name);
            }
            if left.is_empty() {
                return Ok(vec![]);
            }
        }
        #[cfg(test)]
        super::WALKS.set(super::WALKS.get() + 1);
        if !listed {
            return Ok(vec![]);
        }
        let unread = paths
            .iter()
            .filter(|(name, _)| left.contains(name.as_str()));
        Ok(unread.map(|(_, path)| path.clone()).collect())
    }
}

/// Validating, and nothing beside it.
fn plain(daemon: &DaemonView) -> bool {
    matches!(
        daemon,
        DaemonView::Alive {
            stopping: None,
            short: None,
            late: None,
            ..
        }
    )
}
