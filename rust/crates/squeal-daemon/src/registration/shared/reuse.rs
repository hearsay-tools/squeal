//! Whether a kept export is unpacked again (032-1331). A run adds what it
//! observed to the list of its own file. That moves the list, as an edit does,
//! but the file has a result by then, and CI's cannot replace it. Unpacking
//! costs seconds of a processor, so only a file that could win starts it.
use super::*;
use squeal_ci::transfer;
use squeal_keys::digest::sha256_hex;
use std::fs;

/// What the last look at this head left.
#[derive(Default)]
pub(super) struct Last {
    served: Option<Served>,
    pace: Option<Pace>,
    /// Since when, or from when on, files are due that no take has served.
    due: Option<Instant>,
    /// Git did not say what the commit of this export has (032-1349).
    unread: Option<Pause>,
    /// The remote, its branch and the merge base, as Git last said.
    pub(super) start: Option<(String, String, String)>,
}
struct Served {
    /// The import, and the lists that were compared with it.
    id: String,
    lists: ListsView,
    /// Their lists moved, and they go along with the next take.
    waiting: HashSet<TestFileRef>,
}

/// The last take of an export for this worktree.
struct Pace {
    hash: String,
    ended: Instant,
    cost: Duration,
}
/// A share of 1/21 of one processor.
const REST: u32 = 20;
/// The most that a file rests that could take CI's result now.
const SOON: Duration = Duration::from_secs(60);
/// The least and the most for what cannot win now.
const IDLE: (Duration, Duration) = (Duration::from_secs(30), Duration::from_secs(600));

impl Pace {
    /// When the next take is due. One thread serves all worktrees, so what
    /// cannot win has that share for all of them together.
    fn due(&self, soon: bool, worktrees: u32) -> Instant {
        let rest = self.cost.saturating_mul(REST);
        self.ended
            + if soon {
                rest.min(SOON)
            } else {
                rest.saturating_mul(worktrees).clamp(IDLE.0, IDLE.1)
            }
    }
}

/// When to look again for what was due at `due`. A look that began by then and
/// did not serve it has failed: as often as CI is asked, or less if that costs.
fn again(due: Instant, began: Instant, now: Instant, every: Duration) -> Instant {
    if due > began {
        return due;
    }
    now + (now - began).saturating_mul(REST).max(every).min(IDLE.1)
}

/// Git failed. It is asked again at `until`, each time after twice the pause.
pub(super) struct Pause {
    /// What it did not tell. The pause is for that alone.
    pub of: String,
    pub until: Instant,
    length: Duration,
}
impl Pause {
    pub fn after(last: Option<Self>, of: &str, every: Duration) -> Self {
        let last = last.filter(|p| p.of == of);
        let length = last.map_or(every, |p| p.length * 2).min(IDLE.1);
        Self {
            of: of.to_owned(),
            until: Instant::now() + length,
            length,
        }
    }
    pub fn over(&self, now: Instant) -> bool {
        self.until <= now
    }
}

/// What differs here from a commit: each file, and each folder with other names.
struct Edits(HashSet<String>);
impl Edits {
    fn add(&mut self, path: &str, names: bool) {
        if names {
            let folder = path.rsplit_once('/').map_or(".", |(folder, _)| folder);
            self.0.insert(format!("{folder}/"));
        }
        self.0.insert(path.to_owned());
    }
}

impl Work<'_> {
    pub(super) fn served(&self, id: String, waiting: HashSet<TestFileRef>) {
        let lists = self.input.lists.clone();
        let mut last = self.input.last.lock().unwrap();
        if waiting.is_empty() {
            last.unread = None;
        }
        last.served = Some(Served { id, lists, waiting });
        last.due = None;
    }
    /// The files of `commit` are due until Git lists them. `hash`: its export.
    pub(super) fn unread(&self, commit: &str, hash: &str) {
        let mut last = self.input.last.lock().unwrap();
        let before = last.unread.take();
        let first = before.as_ref().is_none_or(|p| p.of != hash);
        let pause = Pause::after(before, hash, self.input.every);
        last.due = Some(pause.until);
        last.unread = Some(pause);
        drop(last);
        if first {
            self.note(&format!(
                "could not list the files of {commit}; tests run here as before"
            ));
        }
    }
    /// What this look did not serve waits for `at`.
    pub(super) fn later(&self, at: Instant) {
        let due = &mut self.input.last.lock().unwrap().due;
        if due.is_some_and(|due| due <= self.began) {
            *due = Some(at);
        }
    }
    /// Nothing is due, or nobody has it.
    pub(super) fn settled(&self) {
        let mut last = self.input.last.lock().unwrap();
        last.due = None;
        last.unread = None;
    }
    pub(super) fn failed(&self) {
        self.input.last.lock().unwrap().due = Some(self.began);
    }
    pub(super) fn due(&self) -> Option<Instant> {
        let due = self.input.last.lock().unwrap().due?;
        Some(again(due, self.began, Instant::now(), self.input.every))
    }
    /// Only a take that completed.
    pub(super) fn paid(&self, hash: String, began: Instant) {
        let pace = Pace {
            hash,
            ended: Instant::now(),
            cost: began.elapsed(),
        };
        self.input.last.lock().unwrap().pace = Some(pace);
    }
    // A worktree with no proof takes the whole export. An existing one only
    // compares files whose lists have since moved (018-79). A content edit
    // alone does not affect a proof at the publication's commit.
    fn relisted(
        &self,
        id: &str,
        hash: &str,
        of: Option<&HashSet<TestFileRef>>,
    ) -> io::Result<Option<HashSet<TestFileRef>>> {
        self.read(|tx| {
            let mut stmt = tx.prepare(
                "SELECT project,path,list,refused FROM import_rekeys
                 WHERE worktree_id=? AND import_id=?",
            )?;
            for own in [id, &hash[..16]] {
                let mut rows = stmt.query([self.input.id.as_str(), own])?;
                let mut mine = false;
                let mut compared = HashMap::new();
                let mut unread = HashSet::new();
                while let Some(row) = rows.next()? {
                    mine = true;
                    let f = TestFileRef::new(row.get::<_, String>(0)?, row.get::<_, String>(1)?);
                    if of.is_some_and(|of| !of.contains(&f)) {
                        continue;
                    }
                    match row.get::<_, Option<String>>(3)?.as_deref() {
                        None | Some("list" | "unlisted") => {
                            compared.insert(f, row.get::<_, String>(2)?);
                        }
                        // Git had not listed the commit, so nothing was compared.
                        Some("commit") => {
                            unread.insert(f);
                        }
                        Some(_) => (),
                    }
                }
                if mine {
                    // Never start a new environment-specific id with a partial
                    // export when only the file-only CLI id had a comparison.
                    let lists = &self.input.lists;
                    let mut due =
                        transfer::moved(tx, compared, |f| lists.paths(f)).map_err(take::sql)?;
                    due.extend(unread);
                    return Ok((own == id || due.is_empty()).then_some(due));
                }
            }
            Ok(None)
        })
    }
    /// False if the file is gone. True is a completed take, or none that is due
    /// now. No take of a `first` one has completed: it is neither compared nor rests.
    pub(super) fn reuse(&self, commit: &str, hash: &str, first: bool) -> io::Result<bool> {
        let id = self.identity(hash)?;
        let lists = &self.input.lists;
        let moved = match &self.input.last.lock().unwrap().served {
            Some(last) if last.id == id => {
                let mut moved = lists.moved(&last.lists);
                moved.extend(last.waiting.iter().cloned());
                Some(moved)
            }
            _ => None,
        };
        if moved.as_ref().is_some_and(HashSet::is_empty) {
            self.settled();
            return Ok(true);
        }
        if !first
            && let Some(pause) = &self.input.last.lock().unwrap().unread
            && pause.of == hash
            && !pause.over(self.began)
        {
            return Ok(true);
        }
        // Until a take completes, whatever happens to this one.
        self.failed();
        let dir = self
            .ctx
            .scratch
            .database(StoreKind::Main)?
            .with_file_name("exports");
        let path = dir.join(hash);
        if dir.is_symlink() || path.is_symlink() || !path.is_file() {
            return Ok(false);
        }
        // The store says what is due. The file is read only to be unpacked.
        let due = if first {
            None
        } else {
            self.relisted(&id, hash, moved.as_ref())?
        };
        if due.as_ref().is_some_and(HashSet::is_empty) {
            self.served(id, HashSet::new());
            return Ok(true);
        }
        if !first && let Some(at) = self.rests(commit, hash, due.as_ref())? {
            if let Some(due) = due {
                self.served(id, due);
            }
            self.input.last.lock().unwrap().due = Some(at);
            return Ok(true);
        }
        let bytes = fs::read(path)?;
        if sha256_hex(&[&bytes]) != hash {
            return Ok(false);
        }
        self.take(commit, &bytes, false, due.as_ref())?;
        Ok(true)
    }
    /// Until when the files that are due wait for their take.
    fn rests(
        &self,
        commit: &str,
        hash: &str,
        due: Option<&HashSet<TestFileRef>>,
    ) -> io::Result<Option<Instant>> {
        let soon = due.map_or(Ok(true), |due| self.could_win(commit, due))?;
        let now = Instant::now();
        let pace = &mut self.input.last.lock().unwrap().pace;
        if pace.as_ref().is_none_or(|p| p.hash != hash) {
            if soon {
                return Ok(None);
            }
            // After a restart nothing says what a take costs.
            *pace = Some(Pace {
                hash: hash.to_owned(),
                ended: now,
                cost: Duration::ZERO,
            });
        }
        let at = pace.as_ref().map(|p| p.due(soon, self.worktrees));
        Ok(at.filter(|at| *at > now))
    }
    /// Whether one of them has no result at its key here, and only inputs that
    /// are as in the export's commit. Any other result of CI has another key.
    /// Not one that runs: its own result comes, and one from CI in the meantime
    /// makes the engine run it twice.
    fn could_win(&self, commit: &str, due: &HashSet<TestFileRef>) -> io::Result<bool> {
        let lists = &self.input.lists;
        let running = self.input.running.lock().unwrap().clone();
        let open = self.read(|tx| {
            let mut held = tx.prepare("SELECT 1 FROM results WHERE key=? LIMIT 1")?;
            let mut open = Vec::new();
            for file in due.iter().filter(|f| !running.contains(f)) {
                if let Some(key) = lists.key(file)
                    && !held.exists([key])?
                {
                    open.push(file);
                }
            }
            Ok(open)
        })?;
        if open.is_empty() {
            return Ok(false);
        }
        // Without an answer from Git it is as if nothing differed.
        let Some(edits) = self.edits(commit) else {
            return Ok(true);
        };
        let edited = lists.having(&mut open.iter().copied(), |name| edits.0.contains(name));
        Ok(open
            .iter()
            .any(|f| !edited.contains(*f) && !edits.0.contains(&f.path)))
    }
    fn edits(&self, commit: &str) -> Option<Edits> {
        let mut edits = Edits(HashSet::new());
        // Another mode with the same bytes is no edit.
        let diff = ["-c", "core.fileMode=false", "diff", "--no-ext-diff"];
        let named = ["--no-renames", "--name-status", "-z", commit, "--"];
        let diff = self.git(&[&diff[..], &named].concat(), 30)?;
        let diff = String::from_utf8_lossy(&diff);
        let mut words = diff.split('\0');
        while let (Some(kind), Some(path)) = (words.next(), words.next()) {
            edits.add(path, matches!(kind, "A" | "D"));
        }
        let new = self.git(&["ls-files", "-o", "--exclude-standard", "-z"], 30)?;
        for path in String::from_utf8_lossy(&new).split_terminator('\0') {
            edits.add(path, true);
        }
        Some(edits)
    }
}

#[cfg(test)]
#[path = "../../../tests/registration/shared_reuse.rs"]
mod tests;
