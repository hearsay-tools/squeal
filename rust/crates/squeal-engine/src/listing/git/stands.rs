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
use folders::{Folder, Seen, is_old, look, read};
use std::{collections::HashMap, hash::RandomState, os::unix::ffi::OsStrExt, time::SystemTime};
mod folders;

/// Tests ask git as well each time, and stop where it says something else.
const ASKS_TOO: bool = cfg!(debug_assertions);

/// What git's answer about these names rests on.
pub(in crate::listing) struct Kept {
    /// With its new and ignored names, as they end `Membership::status`. None:
    /// the last answer cannot stand, but its folders help with the next.
    then: Option<(Arc<Membership>, Vec<u8>)>,
    /// With this index the folders hold something that this does not judge.
    refused: Option<Index>,
    hasher: RandomState,
    folders: Vec<(Box<Path>, Folder)>,
}

/// Of the answer of `git status`. Git names the tracked files first.
fn others(raw: &[u8]) -> io::Result<usize> {
    let other = |r: &&[u8]| matches!(r, [b'?' | b'!', b' ', ..]);
    let first = records(raw)?.find(other);
    Ok(first.map_or(raw.len(), |r| r.as_ptr() as usize - raw.as_ptr() as usize))
}

pub(super) fn now() -> Option<i128> {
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
    /// Reads what git read for `members`, right after its answer. `start`: before
    /// git began. What did not change since then was there as git saw it.
    pub fn new(
        (members, status): (&Arc<Membership>, &Status),
        ledger: &Ledger,
        root: &Root,
        threads: Threads,
        start: i128,
        last: Option<Self>,
    ) -> Option<Self> {
        let old = |at: (i64, i64)| is_old(at, start);
        let Some(Index::Present { ctime, .. }) = members.index else {
            return None;
        };
        let settings = members.settings.as_ref()?;
        let lists = members.lists.as_ref()?.iter().flatten();
        let plain = plain(&settings.core)
            && status.closed.is_empty()
            && status.nested.is_empty()
            && root.trusts_times();
        if !plain {
            return None;
        }
        let mut next = last.unwrap_or_else(|| Self {
            then: None,
            refused: None,
            hasher: RandomState::new(),
            folders: vec![],
        });
        next.then = None;
        if next.refused.is_some() && next.refused == members.index {
            return Some(next);
        }
        next.refused = None;
        if !next.walk(members, status, ledger, root, threads, start) {
            next.folders = vec![];
            next.refused.clone_from(&members.index);
            return Some(next);
        }
        let folder = |f: &Folder| f.seen.is_some() && f.rules.is_none_or(|r| old(r.changed));
        if settings.excludes.is_none_or(|e| old((e.2, e.3)))
            && lists.map(|l| (l.1, l.2)).chain([ctime]).all(old)
            && next.folders.iter().all(|(_, f)| folder(f))
        {
            let at = others(&members.status).ok()?;
            next.then = Some((members.clone(), members.status[at..].to_vec()));
        }
        Some(next)
    }

    /// All folders that git read, from the last ones where these stand.
    fn walk(
        &mut self,
        members: &Membership,
        status: &Status,
        ledger: &Ledger,
        root: &Root,
        threads: Threads,
        start: i128,
    ) -> bool {
        let last: HashMap<_, _> = std::mem::take(&mut self.folders).into_iter().collect();
        let hasher = &self.hasher;
        let one = |path: &Path| -> Option<Folder> {
            let mut folder = match last.get(path) {
                Some(same) if same.seen.is_some() && same.seen == look(root, path) => same.clone(),
                _ => read(root, hasher, path, start)?,
            };
            if folder.rules.is_some() {
                folder.rules = look(root, &path.join(".gitignore"));
            }
            Some(folder)
        };
        // A submodule is a name in the index and a folder here.
        let member = |path: &Path| {
            let id = ledger.paths().lookup(path.as_os_str().as_bytes());
            id.is_some_and(|id| members.ids.binary_search(&id).is_ok())
        };
        let mut next: Vec<Box<Path>> = vec![Path::new("").into()];
        while !next.is_empty() {
            let each = |part: &[Box<Path>]| {
                part.iter()
                    .map(|path| one(path))
                    .collect::<Option<Vec<_>>>()
            };
            let found: Option<Vec<_>> = threads.each(&next, each).into_iter().collect();
            let Some(found) = found else { return false };
            let found: Vec<Folder> = found.into_iter().flatten().collect();
            let below = found.iter().flat_map(|f| &f.below);
            // Git goes into no folder that it calls ignored as a whole.
            let below = below.filter(|path| !status.excluded.contains(&***path));
            let below: Vec<_> = below.cloned().collect();
            if below.iter().any(|path| member(path)) {
                return false;
            }
            let here = std::mem::replace(&mut next, below);
            self.folders.extend(here.into_iter().zip(found));
        }
        true
    }

    /// Whether each folder has the names and the rules that it had.
    fn stands(&mut self, root: &Root, threads: Threads) -> bool {
        let Some(now) = now() else { return false };
        let hasher = &self.hasher;
        let one = |(path, old): &(Box<Path>, Folder)| -> Option<Option<Seen>> {
            let same = old.seen.is_some() && old.seen == look(root, path);
            let seen = if same {
                old.seen
            } else {
                // A file that somebody saved by another name leaves the same names.
                let new = read(root, hasher, path, now)?;
                (new.names == old.names).then_some(new.seen)?
            };
            let rules = old.rules.is_none() || old.rules == look(root, &path.join(".gitignore"));
            rules.then_some(seen)
        };
        let each = |part: &[_]| part.iter().map(one).collect::<Option<Vec<_>>>();
        let found: Option<Vec<_>> = threads.each(&self.folders, each).into_iter().collect();
        let Some(found) = found else { return false };
        for ((_, folder), seen) in self.folders.iter_mut().zip(found.into_iter().flatten()) {
            folder.seen = seen;
        }
        true
    }
}

impl crate::listing::Listing {
    /// What `git status` would say now, from its last answer and a new one about
    /// the tracked files alone.
    pub(super) fn standing(
        &self,
        ledger: &Ledger,
        lists: &Option<IgnoreLists>,
        settings: &Option<Settings>,
    ) -> io::Result<Option<(Status, Arc<Membership>)>> {
        let found = self.taken(ledger, lists, settings)?;
        if !ASKS_TOO {
            return Ok(found);
        }
        let Some((_, members)) = &found else {
            return Ok(None);
        };
        let git = || self.repo.tree()?.raw_status(false).map(|a| a.out);
        let said = git()?;
        if said == members.status {
            return Ok(found);
        }
        // Somebody can have written between the two.
        let again = self.taken(ledger, &self.ignore_lists(), &self.repo.settings()?)?;
        let still = again.is_some_and(|(_, again)| again.status == members.status);
        let text = |raw: &[u8]| String::from_utf8_lossy(raw).replace('\0', "\n");
        assert!(
            !still || git()? != said,
            "032-1422: git status says\n{}\nand it was taken to say\n{}",
            text(&said),
            text(&members.status)
        );
        Ok(None)
    }

    fn taken(
        &self,
        ledger: &Ledger,
        lists: &Option<IgnoreLists>,
        settings: &Option<Settings>,
    ) -> io::Result<Option<(Status, Arc<Membership>)>> {
        let mut kept = self.kept.borrow_mut();
        let Some(kept) = kept.as_mut().filter(|_| !self.moving) else {
            return Ok(None);
        };
        let Some((then, others)) = kept.then.clone() else {
            return Ok(None);
        };
        if !Arc::ptr_eq(&then.owner, ledger.owner())
            || then.index != index(&self.repo.root)
            || then.lists != *lists
            || then.settings != *settings
        {
            return Ok(None);
        }
        let root = Root::open(&self.repo.root)?;
        let (threads, tree) = (Threads::new(self.threads), self.repo.tree()?);
        let (stands, raw) = std::thread::scope(|scope| {
            let stands = scope.spawn(|| kept.stands(&root, threads));
            let raw = tree.tracked_status();
            (stands.join().unwrap_or(false), raw)
        });
        // Both answers are about one index.
        if !stands || then.index != index(&self.repo.root) {
            return Ok(None);
        }
        let mut raw = raw?;
        raw.extend_from_slice(&others);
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
        let members = match self.membership.as_ref().filter(same) {
            Some(old) => old.clone(),
            None => {
                let mut members = Membership::clone(&then);
                members.registration = self.registration.clone();
                members.status = raw;
                Arc::new(members)
            }
        };
        let keeps = self.reads_names.get() && matches!(members.listed, Listed::NotKept);
        Ok((!keeps).then_some((status, members)))
    }

    /// After an answer of git. `start`: see `Kept::new`.
    pub(super) fn keep(
        &self,
        ledger: &Ledger,
        start: Option<i128>,
        answer: (&Arc<Membership>, &Status),
    ) -> io::Result<()> {
        let mut kept = self.kept.borrow_mut();
        let last = kept.take();
        if let Some(start) = start.filter(|_| !self.moving) {
            let root = Root::open(&self.repo.root)?;
            let threads = Threads::new(self.threads);
            *kept = Kept::new(answer, ledger, &root, threads, start, last);
        }
        Ok(())
    }
}
