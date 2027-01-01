//! 032-1318. A test writes a file into a folder that Git ignores and that it
//! also looks at. Its key then moves while it runs, and it would again in the
//! next run, so nobody would ever hear what the test says.
use super::*;

/// What a pass found moved, of which a run can have written some itself.
pub(super) struct Moves {
    files: HashSet<PathId>,
    folders: HashSet<PathId>,
}

impl Moves {
    /// None if more moved than a run of one test can be behind. `presence`:
    /// those of `files` that came or went, which a glob can name too.
    pub fn of(
        ledger: &Ledger,
        listing: &Listing,
        files: &[PathId],
        presence: &HashSet<PathId>,
        folders: &[String],
    ) -> Option<Self> {
        let name = |id: &PathId| str::from_utf8(ledger.paths().resolve(*id)?).ok();
        let settings = |id: &PathId| {
            name(id).is_none_or(|p| p == "squeal.config.json" || p.ends_with(".gitignore"))
        };
        let ignored = |id: &PathId| name(id).is_some_and(|p| listing.git_ignores(p));
        if files.iter().any(settings) || !presence.iter().all(ignored) {
            return None;
        }
        // The worktree itself has no id. Its names are never a run's own.
        let folder = |dir: &String| ledger.paths().lookup(dir.strip_suffix('/')?.as_bytes());
        Some(Self {
            files: files.iter().copied().collect(),
            folders: folders.iter().map(folder).collect::<Option<_>>()?,
        })
    }

    /// Does Git ignore all that moved of this key, none of it code?
    pub fn by_run(
        &self,
        ledger: &Ledger,
        listing: &Listing,
        keying: &Keying,
        index: &Index,
        file: &TestFileRef,
    ) -> bool {
        let Some(key) = index.get(ledger, file) else {
            return false;
        };
        let ignored = |id: PathId| {
            let name = ledger.paths().resolve(id);
            let name = name.and_then(|name| str::from_utf8(name).ok());
            name.is_some_and(|name| listing.git_ignores(name))
        };
        let folders = key.listings.iter().filter_map(|(dir, _)| *dir);
        let folders = folders.filter(|dir| self.folders.contains(dir));
        let files = key.inputs.iter().copied();
        let mut files = files.filter(|p| self.files.contains(p)).peekable();
        let mut folders = folders.peekable();
        (files.peek().is_some() || folders.peek().is_some())
            && folders.all(ignored)
            && files.all(|id| ignored(id) && !keying.is_code(ledger, file, index, id))
    }
}

impl WorktreeEngine {
    /// Has nothing but that moved the key of this file since its open run was sent?
    /// `reads`: or what that run, which has ended, read below an ignored folder for
    /// the first time.
    pub(super) fn moved_by_run(
        &self,
        next: &Inventory,
        id: FileId,
        file: &TestFileRef,
        reads: bool,
    ) -> bool {
        let of_file = |f: &&Flight| (reads || f.active()) && f.tier.files.contains(&id);
        let mut runs = self.flights.iter().filter(of_file).peekable();
        if next.partial || self.inventory.partial || runs.peek().is_none() {
            return false;
        }
        let environment = |i: &Inventory| {
            let project = i.index.as_ref()?.projects.get(&file.project)?;
            Some(project.environment.hash.clone())
        };
        // Of a name that Git does not ignore, somebody else can have been the maker.
        let ignored = || {
            let key = |i: &Inventory| i.index.as_ref()?.get(&self.ledger, file).cloned();
            let (Some(old), Some(new)) = (key(&self.inventory), key(next)) else {
                return false;
            };
            let names = |id: &PathId| str::from_utf8(self.ledger.paths().resolve(*id)?).ok();
            let old: HashSet<_> = old.inputs.iter().collect();
            let mut read = new.inputs.iter().filter(|p| !old.contains(p));
            read.all(|p| names(p).is_some_and(|p| self.listing.git_ignores(p)))
        };
        environment(next) == environment(&self.inventory)
            && runs.all(|f| {
                let own = f.by_run.contains(&id) || reads && f.learned.is_some();
                own && !f.barred.contains(&id) && !f.bar_all
            })
            && (!reads || ignored())
    }
}
