//! Named requests use promotion. Group requests stay on group lanes.
use super::*;
use squeal_scheduler::{Origin, Work};

impl WorktreeEngine {
    /// Promote a named request, including an unseen baseline miss. No remote fallback.
    pub fn request(&mut self, files: &[TestFileRef], until: u64) -> io::Result<()> {
        if self.remote().is_some_and(|r| r.dormant()) || !self.remote.owed.is_empty() {
            let answer = self.wake_remote(true);
            if answer.is_ok() || self.remote().is_some_and(|r| r.waits_for_lease()) {
                self.remote.owed.push((files.to_vec(), until));
            }
            return answer.map_err(io::Error::other);
        }
        if let Some(remote) = self.remote() {
            remote.reach_now();
        }
        self.request_local(files, Some(until), false)
    }

    /// Join or enqueue a broad wait without promoting it onto the named batch lane.
    pub fn request_backlog(&mut self, files: &[TestFileRef]) -> io::Result<()> {
        self.wake_remote(false).map_err(io::Error::other)?;
        self.request_local(files, None, false)?;
        self.scheduler.release_catch_up(None);
        Ok(())
    }

    /// Request a fresh dispatch even for settled keys. For isolated local
    /// kit plays only: never replace an active flight or wake a remote.
    /// `until` is the promotion deadline, not a bypass of holds or claims.
    pub fn request_forced(&mut self, files: &[TestFileRef], until: u64) -> io::Result<()> {
        if self.flight.is_some() || self.remote().is_some() {
            return Err(io::Error::other(
                "forced dispatch requires an idle local engine",
            ));
        }
        self.request_local(files, Some(until), true)
    }

    fn request_local(
        &mut self,
        files: &[TestFileRef],
        until: Option<u64>,
        forced: bool,
    ) -> io::Result<()> {
        if !self.control().ready {
            return Err(io::Error::other("not ready to request tests"));
        }
        let mut ids = vec![];
        for f in files {
            let id = self
                .inventory
                .id(&self.ledger, f)
                .ok_or_else(|| io::Error::other(format!("not listed: {f:?}")))?;
            ids.push(id);
        }
        for (&id, file) in ids.iter().zip(files) {
            if forced
                || self
                    .scheduler
                    .state(id)
                    .is_none_or(|(_, phase)| phase == Phase::Unknown)
            {
                let mut work = self.work(&self.inventory, id, file);
                work.forced = forced;
                self.scheduler.enqueue(self.now, work, Origin::Backlog);
            }
            self.scheduler
                .request(id, self.inventory.key(&self.ledger, file));
        }
        if let Some(until) = until {
            self.scheduler.promote(self.now, &ids, until);
        }
        self.planner_wake = None;
        if self.state == State::Quiet {
            self.reconcile();
        }
        Ok(())
    }

    /// Request every keyed miss of each named test group in this inventory.
    /// Return the number of files queued or joined. A rekey can supersede them.
    pub fn request_groups(&mut self, names: &[String]) -> io::Result<usize> {
        self.wake_remote(false).map_err(io::Error::other)?;
        if !self.control().ready {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let mut wanted: HashSet<_> = names.iter().map(String::as_str).collect();
        let mut owners = HashSet::new();
        for (id, group) in self.config.facts.groups().iter().enumerate() {
            if group.select_kind() != "lint"
                && group.name.as_str().is_some_and(|name| wanted.remove(name))
            {
                owners.insert(id);
            }
        }
        // Reject the whole request before changing any entry, including on reload.
        if owners.is_empty() || !wanted.is_empty() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut queued = 0;
        let inventory = &self.inventory;
        for (id, _, key) in inventory.rows() {
            if !owners.contains(&inventory.owner(id))
                || (!key.unmade.is_empty() && self.remote().is_none())
                || key.key.is_empty()
            {
                continue;
            }
            match self.scheduler.state(id).map(|(_, phase)| phase) {
                Some(Phase::Settled) => continue,
                Some(Phase::Running(_)) => {
                    queued += 1;
                    continue;
                }
                Some(Phase::Queued) => (),
                Some(Phase::Unknown) | None => {
                    let file = inventory.file(&self.ledger, id);
                    let work = self.work(inventory, id, &file);
                    self.scheduler.enqueue(self.now, work, Origin::Backlog);
                }
            }
            queued += usize::from(self.scheduler.request(id, &key.key));
        }
        self.nudge_pending();
        if self.state == State::Quiet {
            self.reconcile();
        }
        Ok(queued)
    }

    /// Invalidate a cached sleep only. The next step checks all lanes against
    /// idle, hold, moment, ordering and load. A quiet engine wakes if runnable.
    pub fn nudge_pending(&mut self) {
        self.planner_wake = None;
    }
}

// 011-25: cut only new edit misses, never a baseline, promotion or group.
// A direct edit or namesake does not spend the runner part's short-file budget.
impl WorktreeEngine {
    pub(super) fn enqueue_edits(&mut self, next: &Inventory, mut edits: Vec<(TestFileRef, Work)>) {
        let size = self.config.policy["tierSize"].as_i64().unwrap() as usize;
        if edits.len() <= size {
            for (_, work) in edits {
                self.scheduler.enqueue(self.now, work, Origin::Edit);
            }
            return;
        }
        let tests: HashSet<_> = next.files(&self.ledger).map(|(_, f)| f.path).collect();
        let sources = self.changed.iter().filter_map(|&id| {
            let path = str::from_utf8(self.ledger.paths().resolve(id)?).ok()?;
            (!tests.contains(path)).then_some(path)
        });
        let named = namesakes(&tests, sources);
        edits.sort_by(|(a, x), (b, y)| {
            (
                x.part,
                x.duration_ms.unwrap_or(u64::MAX),
                &a.project,
                &a.path,
            )
                .cmp(&(
                    y.part,
                    y.duration_ms.unwrap_or(u64::MAX),
                    &b.project,
                    &b.path,
                ))
        });
        let mut remaining = vec![size; self.config.hosts.len()];
        for (file, work) in edits {
            let path = self.ledger.paths().lookup(file.path.as_bytes()).unwrap();
            let budget = &mut remaining[work.part as usize];
            let origin = if self.changed.contains(&path) || named.contains(file.path.as_str()) {
                Origin::Edit
            } else if *budget > 0 {
                *budget -= 1;
                Origin::Edit
            } else {
                Origin::EditCatchUp
            };
            self.scheduler.enqueue(self.now, work, origin);
        }
    }
}

// As in namesakes.ts, prefer siblings, __tests__ and mirrored src trees.
// Only a unique name can match outside those directories.
fn namesakes<'a, 'b>(
    tests: &'a HashSet<String>,
    sources: impl Iterator<Item = &'b str>,
) -> HashSet<&'a str> {
    fn split(path: &str) -> Option<(&str, bool)> {
        let (stem, ext) = path.rsplit('/').next()?.rsplit_once('.')?;
        match ext {
            "py" => Some((stem, true)),
            "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs" => Some((stem, false)),
            _ => None,
        }
    }
    let mut by_name = HashMap::<_, Vec<&str>>::new();
    for test in tests {
        let Some((stem, python)) = split(test) else {
            continue;
        };
        let name = if python {
            stem.strip_prefix("test_")
                .or_else(|| stem.strip_suffix("_test"))
        } else {
            stem.strip_suffix(".test")
                .or_else(|| stem.strip_suffix(".spec"))
                .or_else(|| (test.rsplit('/').nth(1) == Some("__tests__")).then_some(stem))
        };
        if let Some(name) = name.filter(|s| !s.is_empty()) {
            by_name.entry((name, python)).or_default().push(test);
        }
    }
    let mut kept = HashSet::new();
    for source in sources {
        let Some(key) = split(source) else { continue };
        if key.0 == "index" {
            continue;
        }
        let Some(matches) = by_name.get(&key) else {
            continue;
        };
        let dir = Path::new(source).parent().unwrap();
        let mut dirs = vec![dir.to_owned(), dir.join("__tests__")];
        if let Some(src) = dir.ancestors().filter(|p| p.ends_with("src")).last() {
            for tree in ["test", "tests"] {
                dirs.push(
                    src.with_file_name(tree)
                        .join(dir.strip_prefix(src).unwrap()),
                );
            }
        }
        for &test in matches {
            if matches.len() == 1 || dirs.iter().any(|d| Path::new(test).parent() == Some(d)) {
                kept.insert(test);
            }
        }
    }
    kept
}
