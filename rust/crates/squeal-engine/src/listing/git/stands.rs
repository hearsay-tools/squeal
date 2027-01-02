//! 032-1422. The new and the ignored names of the last answer of `git status`
//! stand for what git would say now, or git is asked for them. What they rest on
//! is read from the disk in the same look: the index, git's settings, each list
//! of ignored files, and the names in each folder that git read. No event of the
//! watch counts here. The tracked files, HEAD and conflicts are asked of git in
//! any case, so no state or mark of a tracked file can matter.
//!
//! Where this cannot tell, it keeps nothing, and the next look asks as well.
use super::*;
use crate::listing::{inspect::Root, split::Threads};
use folders::{Folder, is_old, look, read};
use std::{
    collections::HashMap, ffi::OsStr, hash::RandomState, os::unix::ffi::OsStrExt,
    panic::resume_unwind, time::SystemTime,
};
mod agrees;
mod folders;
fn note(root: &Path, text: &str) {
    use std::io::Write;
    let own = root.join(".git");
    let dir = match std::fs::read_to_string(&own) {
        Ok(text) => {
            let own = PathBuf::from(text.trim_start_matches("gitdir: ").trim());
            own.ancestors().nth(2).map(Path::to_path_buf).unwrap_or(own)
        }
        Err(_) => own,
    };
    let log = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("looks-1422.log"));
    let _ = log.and_then(|mut log| log.write_all(format!("{text}\n").as_bytes()));
}
/// What git's answer about these names rests on.
pub(in crate::listing) struct Kept {
    /// With its new and ignored names, as they end `Membership::status`. None:
    /// the last answer cannot stand, but its folders help with the next.
    then: Option<(Arc<Membership>, Vec<u8>)>,
    /// With this index the folders hold something that this does not judge.
    refused: Option<Index>,
    /// The settings of the last look were not `plain`.
    odd: bool,
    hasher: RandomState,
    /// As they were before git's answer, or since the last look.
    folders: HashMap<Box<Path>, Folder>,
    /// A later look found each of them untouched, so git read these names too.
    /// Until then a name can have come for git alone, and be gone again.
    confirmed: bool,
}

/// Of the answer of `git status`. Git names the tracked files first.
fn others(raw: &[u8]) -> io::Result<usize> {
    let other = |r: &&[u8]| matches!(r, [b'?' | b'!', b' ', ..]);
    let first = records(raw)?.find(other);
    Ok(first.map_or(raw.len(), |r| r.as_ptr() as usize - raw.as_ptr() as usize))
}

fn now() -> Option<i128> {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    Some(now.ok()?.as_nanos() as i128)
}

/// Settings with which an answer may rest on more than the disk, or names may
/// not be what they are there.
fn plain(core: &[u8]) -> bool {
    const ODD: [&[u8]; 6] = [
        b"core.fsmonitor",
        b"core.untrackedcache",
        b"core.sparsecheckout",
        b"core.worktree",
        b"core.ignorecase",
        b"core.precomposeunicode",
    ];
    let off = |v: &[u8]| matches!(v, b"" | b"0" | b"false" | b"no" | b"off" | b"keep");
    records(core).is_ok_and(|mut all| {
        all.all(|entry| {
            let (name, value) = match entry.iter().position(|&b| b == b'\n') {
                Some(at) => (&entry[..at], Some(&entry[at + 1..])),
                None => (entry, None),
            };
            !ODD.contains(&name) || value.is_some_and(|v| off(&v.to_ascii_lowercase()))
        })
    })
}

impl Kept {
    fn new() -> Self {
        Self {
            then: None,
            refused: None,
            odd: false,
            hasher: RandomState::new(),
            folders: HashMap::new(),
            confirmed: false,
        }
    }

    /// Looks at each folder, before git is asked. Whether all of them have the
    /// names and the rules that git saw. `start`: before this look.
    fn look(&mut self, root: &Root, threads: Threads, start: i128) -> bool {
        let hasher = &self.hasher;
        // None: as it was. Some(None): gone, or nothing that this can judge.
        let one = |path: &Path, old: &Folder| -> Option<Option<Folder>> {
            let rules = || look(root, &path.join(".gitignore"));
            let same = old.is_known()
                && old.seen == look(root, path)
                && (old.rules.is_none() || old.rules == rules());
            if same {
                return None;
            }
            Some(read(root, hasher, path, start))
        };
        let all: Vec<_> = self.folders.iter().collect();
        let news = threads.each(&all, |part| {
            let news = part
                .iter()
                .map(|(path, old)| one(path, old).map(|new| ((*path).clone(), new)));
            news.collect::<Vec<_>>()
        });
        let mut stands = true;
        let mut untouched = true;
        for (path, new) in news.into_iter().flatten().flatten() {
            untouched = false;
            let Some(new) = new else {
                self.folders.remove(&path);
                stands = false;
                continue;
            };
            // A file that somebody saved by another name leaves the same names.
            let (names, rules) = (new.names, new.rules);
            let old = self.folders.insert(path, new);
            stands &= old.is_some_and(|old| old.names == names && old.rules == rules);
        }
        self.confirmed = untouched || self.confirmed && stands;
        self.confirmed
    }

    /// After git's answer. `look` came before it, so only new folders are read
    /// here: none of them changed since `start`, or the answer is not kept.
    fn renew(
        &mut self,
        (status, members): &(Status, Arc<Membership>),
        ledger: &Ledger,
        root: &Root,
        threads: Threads,
        start: i128,
    ) {
        let odd = !status.closed.is_empty() || !status.nested.is_empty();
        if odd || !self.walk(members, status, ledger, root, threads, start) {
            self.folders = HashMap::new();
            self.refused.clone_from(&members.index);
            return;
        }
        self.confirmed = false;
        let old = |at: (i64, i64)| is_old(at, start);
        let rests = || {
            let Some(Index::Present { ctime, .. }) = members.index else {
                return None;
            };
            let excludes = members.settings.as_ref()?.excludes;
            let lists = members.lists.as_ref()?.iter().flatten();
            let mut times = (lists.map(|l| (l.1, l.2)))
                .chain(excludes.map(|e| (e.2, e.3)))
                .chain([ctime]);
            let known = times.all(old) && self.folders.values().all(Folder::is_known);
            known.then_some(others(&members.status).ok()?)
        };
        self.then = rests().map(|at| (members.clone(), members.status[at..].to_vec()));
    }

    /// Keeps the folders that git reads now, with those that are new.
    fn walk(
        &mut self,
        members: &Membership,
        status: &Status,
        ledger: &Ledger,
        root: &Root,
        threads: Threads,
        start: i128,
    ) -> bool {
        // A submodule is a name in the index and a folder here.
        let member = |path: &Path| {
            let id = ledger.paths().lookup(path.as_os_str().as_bytes());
            id.is_some_and(|id| members.ids.binary_search(&id).is_ok())
        };
        let mut last = std::mem::take(&mut self.folders);
        let mut next: Vec<Box<Path>> = vec![Path::new("").into()];
        while !next.is_empty() {
            let (old, new): (Vec<_>, Vec<_>) =
                (next.into_iter()).partition(|path| last.contains_key(path));
            let hasher = &self.hasher;
            let found = threads.each(&new, |part| {
                let found = part.iter().map(|path| read(root, hasher, path, start));
                found.collect::<Option<Vec<_>>>()
            });
            let Some(found) = found.into_iter().collect::<Option<Vec<_>>>() else {
                return false;
            };
            let old = old.into_iter().filter_map(|path| last.remove_entry(&path));
            let here: Vec<_> = old
                .chain(new.into_iter().zip(found.into_iter().flatten()))
                .collect();
            next = vec![];
            for (path, folder) in here {
                for name in &folder.below {
                    let path = path.join(OsStr::from_bytes(name));
                    // Git goes into no folder that it calls ignored as a whole.
                    if status.excluded.contains(&path) {
                        continue;
                    }
                    if member(&path) {
                        return false;
                    }
                    next.push(path.into());
                }
                self.folders.insert(path, folder);
            }
        }
        true
    }
}

impl crate::listing::Listing {
    /// What `git status` says, or would say: from its last answer and a new one
    /// about the tracked files alone.
    pub(in crate::listing) fn membership(
        &self,
        ledger: &mut Ledger,
    ) -> io::Result<(Status, Arc<Membership>)> {
        if let Some(known) = self.known(ledger)? {
            return Ok(known);
        }
        self.git_looks.set(self.git_looks.get() + 1);
        let (start, here, lists) = (now(), index(&self.repo.root), self.ignore_lists());
        let root = Root::open(&self.repo.root)?;
        let threads = Threads::new(self.threads);
        let mut kept = self.kept.take().unwrap_or_else(Kept::new);
        let refused = kept.refused.is_some() && kept.refused == here;
        let start = start.filter(|_| !refused && !self.moving && root.trusts_times());
        // A hook or a wait has little time, and no use for the settings then.
        if self.repo.deadline.is_some() && (start.is_none() || kept.odd) {
            self.kept.replace(Some(kept));
            return self.ask(ledger, lists, None);
        }
        let repo = &self.repo;
        let (settings, stands) = std::thread::scope(|scope| {
            let settings = scope.spawn(|| repo.settings());
            let stands = start.is_some_and(|start| kept.look(&root, threads, start));
            let settings = settings.join();
            (settings.unwrap_or_else(|e| resume_unwind(e)), stands)
        });
        let settings = settings?;
        if !settings.as_ref().is_some_and(|s| plain(&s.core)) {
            kept = Kept::new();
            kept.odd = true;
        }
        let Some(start) = start.filter(|_| !kept.odd) else {
            self.kept.replace(Some(kept));
            return self.ask(ledger, lists, settings);
        };
        kept.refused = None;
        let then = kept.then.take().filter(|(then, _)| {
            stands
                && Arc::ptr_eq(&then.owner, ledger.owner())
                && then.index == here
                && then.lists == lists
                && then.settings == settings
        });
        if let Some((then, others)) = then
            && let Some(answer) = self.standing(&then, &others)?
            && self.agrees(&answer.1, &others, &(here, lists, settings.clone()), || {
                now().is_some_and(|now| kept.look(&root, threads, now))
            })?
        {
            kept.then = Some((then, others));
            self.standing_looks.set(self.standing_looks.get() + 1);
            note(&self.repo.root, "stands");
            self.kept.replace(Some(kept));
            return Ok(answer);
        }
        note(&self.repo.root, if stands { "asks-other" } else { "asks-folders" });
        let answer = self.ask(ledger, lists, settings)?;
        kept.renew(&answer, ledger, &root, threads, start);
        self.kept.replace(Some(kept));
        Ok(answer)
    }

    fn standing(
        &self,
        then: &Arc<Membership>,
        others: &[u8],
    ) -> io::Result<Option<(Status, Arc<Membership>)>> {
        let mut raw = self.repo.tree()?.tracked_status()?;
        // Both answers are about one index.
        let keeps = self.reads_names.get() && matches!(then.listed, Listed::NotKept);
        if keeps || then.index != index(&self.repo.root) {
            return Ok(None);
        }
        raw.extend_from_slice(others);
        let status = Status::parse(&raw)?;
        let same = |old: &&Arc<Membership>| {
            Arc::ptr_eq(&old.owner, &then.owner)
                && Arc::ptr_eq(&old.registration, &self.registration)
                && old.index == then.index
                && old.lists == then.lists
                && old.settings == then.settings
                && old.status == raw
                && old.closed.is_empty()
        };
        if let Some(old) = self.membership.as_ref().filter(same) {
            return Ok(Some((status, old.clone())));
        }
        let mut members = Membership::clone(then);
        members.registration = self.registration.clone();
        members.status = raw;
        Ok(Some((status, Arc::new(members))))
    }
}
