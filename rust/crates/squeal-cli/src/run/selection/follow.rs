//! A request's files, held against a later inventory (`../NOTES.md`).
use super::*;
use std::hash::{DefaultHasher, Hash, Hasher};

/// Every file at its key, so a poll that moved nothing costs no selection.
pub(super) fn print(reply: &Value) -> io::Result<u64> {
    let mut hash = DefaultHasher::new();
    revision(reply)?.hash(&mut hash);
    for row in rows(reply)? {
        for name in ["project", "path", "key"] {
            row[name].as_str().hash(&mut hash);
        }
    }
    Ok(hash.finish())
}

impl Plan {
    /// The settings that the request was read with still choose its files.
    pub(in crate::run) fn chooses(&self) -> bool {
        self.args.mode == Mode::All
            || Value::Object(load_policy(&self.root).policy) == self.settings
    }
}

impl Selection {
    /// A request follows the worktree (032-735, 032-697), a checkpoint here as in
    /// the daemon: its files are those of this inventory, each at its present
    /// key. What the request knew of a file stays. False when other settings
    /// chose the files.
    pub(super) fn follow(&mut self, plan: &Plan, live: &Live, reply: &Value) -> io::Result<bool> {
        if !plan.chooses() {
            return Ok(false);
        }
        let later = Self::new(plan, live, reply)?;
        let mut at = HashMap::new();
        for (i, row) in rows(reply)?.iter().enumerate() {
            let file = TestFileRef::from_json(row).ok_or(io::ErrorKind::InvalidData)?;
            at.insert(file, (i, row["key"].as_str().unwrap_or_default()));
        }
        self.files.retain(|f| later.covered.contains(&f.file));
        for f in &mut self.files {
            let key = at[&f.file].1;
            if f.key != key {
                f.key = key.into();
                f.again |= f.asked;
                (f.asked, f.rests) = (false, false);
            }
        }
        // Durations move the tier cut of narrow paths, and a run changes them.
        // So such a cut takes no new file.
        if later.omitted == 0 {
            let known: HashSet<_> = self.files.iter().map(|f| f.file.clone()).collect();
            let new = later.files.into_iter();
            self.files
                .extend(new.filter(|f| !known.contains(&f.file)).map(|f| File {
                    initial: false,
                    prior: Value::Null,
                    asked: false,
                    ..f
                }));
            self.files.sort_by_key(|f| at[&f.file].0);
        }
        self.omitted = later.covered.len() - self.files.len();
        self.not_run = later.not_run;
        self.open = later.open;
        (self.unmatched, self.others) = (later.unmatched, later.others);
        self.seen = later.seen;
        Ok(true)
    }
    /// A result at the key of another worktree's walk is no answer yet. The
    /// daemon makes its own walk of the files that somebody asks about first.
    pub(super) fn confirm(&self, live: &Live) {
        const AT_ONCE: usize = 64;
        let files = self.files.iter().filter(|f| f.confirms).take(AT_ONCE);
        let files: Vec<_> = files.map(|f| (f.file.clone(), f.key.clone())).collect();
        if !files.is_empty() {
            let revision = self.read;
            // Without it they come in their turn.
            let _ = live.explicit(squeal_daemon::socket::Explicit::Holding { revision, files });
        }
    }
    /// Asks once for each file of a group that has no result at its present key.
    /// One that rests is not asked for a second time, so a test that moves its
    /// own key with every run ends. Says whether it asked for any.
    pub(super) fn ask(&mut self, live: &Live, reply: &Value) -> io::Result<bool> {
        let rests: HashSet<_> = rows(reply)?
            .iter()
            .filter(|row| row["rests"].as_bool() == Some(true))
            .filter_map(TestFileRef::from_json)
            .collect();
        let owed = |f: &&mut File| {
            !f.asked
                && !f.confirms
                && !matches!(f.result, "passed" | "failed")
                && !(f.again && rests.contains(&f.file))
        };
        let (mut new, mut again) = (vec![], vec![]);
        for f in self.files.iter_mut().filter(owed) {
            let to = if f.again { &mut again } else { &mut new };
            to.push(f.file.clone());
        }
        live.queue(&new)?;
        live.queue_again(&again)?;
        for f in self.files.iter_mut().filter(owed) {
            (f.asked, f.initial, f.result) = (true, false, "not-finished");
        }
        Ok(!new.is_empty() || !again.is_empty())
    }
    /// A test that lists a folder in which somebody writes has no result and no
    /// run. It gets one once nobody does (032-1394).
    pub(super) fn wait_for_folders(&mut self, rows: &HashMap<TestFileRef, &Value>) {
        let others = self.files.iter().any(|f| f.result == "not-finished");
        self.folder = None;
        for f in self.files.iter_mut().filter(|f| f.result == "unknown") {
            let row = rows.get(&f.file).filter(|row| row["key"] == f.key.as_str());
            if let Some(folder) = row.and_then(|row| row["awaitsFolder"].as_str()) {
                (f.result, f.unsaved) = ("not-finished", false);
                self.folder = (!others).then(|| folder.into());
            }
        }
    }
}

/// Why there is no result, and who can change that.
pub(super) fn writes_in(folder: &str) -> String {
    format!(
        "a program writes in {folder} all the time, and a test that lists this folder has no result before that ends"
    )
}
/// For a request without a limit.
pub(in crate::run) fn gives_up(folder: &str) -> String {
    let why = writes_in(folder);
    format!("{why}; end the program, or wait for longer with --wait <ms>")
}
