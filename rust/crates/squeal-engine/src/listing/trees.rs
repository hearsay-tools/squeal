//! A recursive read reaches directories no ledger file names: an empty one, or
//! one holding ignored files only (032-530). Follow the tree on disk in the
//! pass that reads its views. Key time only looks up what that pass found.
use super::{
    Listing, Pass,
    again::{Nested, Way},
    inspect::{Entry, Root, Walk},
    restless::{Found, Restless},
    scratch::Stamp as Times,
    settled::settled,
    split::Threads,
    views::{Affected, Directory, Read, Views, bare, directory, listing, look},
};
use crate::{
    paths::PathId,
    revision::{Ledger, Staged},
};
use rustix::fs::{AtFlags, FileType, statat};
use squeal_keys::js::sort_utf16;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    io,
    path::Path,
};

/// Beyond this many directories a tree is not followed again by this
/// registration, and its results are refused. Every pass, also one a hook
/// waits for, reads each of them. The ones ledger files name it read before
/// (032-530), the others cost some 20 us each: 0.4 s in the worst tree.
const LIMIT: usize = 20_000;

/// What the last pass found below one root. Unsorted trees never escape.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Tree {
    /// Also the ones that cannot be listed, so that becoming one moves the key.
    dirs: Vec<PathId>,
    /// Every directory a recursive read can reach is in `dirs` and was listed.
    whole: bool,
    /// It has a link, to a file or to nothing.
    linked: bool,
    oversized: bool,
}

#[derive(Default)]
#[cfg_attr(test, derive(Clone, PartialEq))]
pub(super) struct Trees {
    /// None until a pass has followed the root.
    roots: BTreeMap<Directory, Option<Tree>>,
    all: HashSet<PathId>,
}

/// What is at the path of a listed folder, as far as a pass tells it apart.
#[derive(Eq, PartialEq)]
pub(crate) enum There {
    Nothing,
    File,
    Other,
    /// Whether it leads to a folder.
    Link(bool),
    /// Whether it is in a nested repository.
    Folder(Times, bool),
}

/// One pass over the registered views and trees.
pub(super) struct Observed {
    pub views: Views,
    pub trees: Trees,
    pub moved: Vec<String>,
    /// The worktree itself is in `moved` as a folder that a glob lists.
    pub whole_top: bool,
    /// None of `moved` had been observed before.
    pub first: bool,
    /// Folders that moved by themselves, and hidden ones (032-1394).
    pub found: Vec<Found>,
}

impl Observed {
    /// The names of the worktree itself moved, for the tests that list it.
    pub fn name_top(&mut self, moved: bool) {
        if moved && self.moved.iter().all(|name| name != "./") {
            self.moved.push("./".into());
            sort_utf16(&mut self.moved);
        }
        self.first &= !moved;
    }
}

struct Looks<'a> {
    root: &'a Root,
    views: Views,
    /// Those that the pass before had too, read on several threads.
    ahead: HashMap<Directory, Read>,
    restless: &'a Restless,
    /// Now, if a folder that stands still may be listed again.
    frees: Option<u64>,
    found: Vec<Found>,
}

impl Looks<'_> {
    fn look(&mut self, ledger: &Ledger, dir: Directory) -> io::Result<()> {
        if !self.views.contains_key(&dir) {
            let read = if self.restless.hides(dir) {
                let name = bare(ledger, dir)?;
                let (read, found) = self.restless.shown(self.root, name, dir, self.frees)?;
                self.found.push(found);
                read
            } else {
                match self.ahead.remove(&dir) {
                    Some(found) => found,
                    None => look(self.root, bare(ledger, dir)?)?.0,
                }
            };
            self.views.insert(dir, Some(read));
        }
        Ok(())
    }

    /// One that cannot be read is left for `look`, which says why.
    fn look_ahead(&mut self, threads: Threads, ledger: &Ledger, dirs: &[Directory]) {
        let parts = threads.each(dirs, |part| {
            let read =
                |&dir: &Directory| Some((dir, look(self.root, bare(ledger, dir).ok()?).ok()?.0));
            part.iter().filter_map(read).collect::<Vec<_>>()
        });
        self.ahead.extend(parts.into_iter().flatten());
    }

    fn follow(&mut self, ledger: &mut Ledger, top: Directory) -> io::Result<Tree> {
        let mut tree = Tree {
            whole: true,
            ..Tree::default()
        };
        let mut queue = vec![top];
        while let Some(dir) = queue.pop() {
            self.look(ledger, dir)?;
            let read = self.views[&dir].as_ref().unwrap();
            // A link, a nested checkout, an unreadable directory or a raw
            // name. A child that is gone again moves its parent's next read.
            if !read.listed() || read.nested() || (dir != top && read.absent()) {
                tree.whole = false;
                continue;
            }
            let inner = read.inner();
            let base = bare(ledger, dir)?.as_bytes().to_vec();
            for (name, kind) in inner.iter().flat_map(|inner| inner.iter()) {
                let mut path = base.clone();
                if !path.is_empty() {
                    path.push(b'/');
                }
                path.extend_from_slice(name);
                if *kind == FileType::Symlink
                    && !statat(&self.root.fd, path.as_slice(), AtFlags::empty())
                        .is_ok_and(|s| FileType::from_raw_mode(s.st_mode).is_dir())
                {
                    tree.linked = true;
                    continue;
                }
                // Node lists what is in them, but the recorder does not report
                // it, and no install or git entry keys a directory made there.
                if name == b"node_modules" || name == b".git" {
                    tree.whole = false;
                    continue;
                }
                let id = ledger.intern(&path)?;
                tree.dirs.push(id);
                // Node lists through a link to a directory. Looking at it
                // finds it cannot be listed here.
                queue.push(Some(id));
            }
            if tree.dirs.len() > LIMIT {
                return Ok(Tree {
                    oversized: true,
                    ..Tree::default()
                });
            }
        }
        tree.dirs.sort_unstable();
        Ok(tree)
    }
}

impl Trees {
    fn new(roots: BTreeMap<Directory, Option<Tree>>) -> Self {
        let all = roots
            .values()
            .flatten()
            .flat_map(|tree| tree.dirs.iter().copied())
            .collect();
        Self { roots, all }
    }
}

impl Pass {
    /// Registered listing paths to invalidate, even on a view-only pass.
    pub fn moved(&self) -> &[String] {
        &self.observed.moved
    }
    /// Whether `./` in `moved` stands for the tests that list the worktree
    /// itself, and whether for the globs and settings that do.
    pub(crate) fn tops(&self) -> (bool, bool) {
        (self.top_moved, self.observed.whole_top)
    }
    /// Nothing that an earlier pass observed is in `moved`.
    pub fn first_seen(&self) -> bool {
        self.observed.first
    }
}

/// In the order of `names`, but asked in path order. `asked` comes after each.
fn there(root: &Root, names: &[&Path], mut asked: impl FnMut(&Path)) -> Option<Vec<There>> {
    let mut order: Vec<_> = (0..names.len()).collect();
    order.sort_unstable_by_key(|&at| names[at]);
    let mut found: Vec<_> = names.iter().map(|_| There::Nothing).collect();
    let mut way = Way::new(root, Nested::Told);
    for at in order {
        let name = names[at];
        found[at] = match way.enter(name).ok()? {
            None => There::Folder(Times::settled(way.here())?, way.nested()),
            Some(Entry::Missing) => There::Nothing,
            Some(Entry::File(..)) => There::File,
            Some(Entry::Outside | Entry::Closed | Entry::Other) => There::Other,
            Some(Entry::Link(_)) => There::Link(
                statat(&root.fd, name, AtFlags::empty())
                    .is_ok_and(|s| FileType::from_raw_mode(s.st_mode).is_dir()),
            ),
            // It came between two questions.
            Some(Entry::Directory(_)) => return None,
        };
        asked(name);
    }
    way.end().ok()?;
    Some(found)
}

#[cfg(test)]
mod tests;

impl Listing {
    /// Register the root of a recursive read. True until a pass followed it.
    pub(crate) fn follow(&mut self, dir: Directory) -> bool {
        if let std::collections::btree_map::Entry::Vacant(slot) = self.trees.roots.entry(dir) {
            slot.insert(None);
            self.registration = std::sync::Arc::new(());
        }
        self.trees.roots[&dir].is_none()
    }

    /// Is this listing path in a followed tree, so observed without a name?
    pub(crate) fn followed(&self, ledger: &Ledger, listing: &str) -> bool {
        directory(listing)
            .ok()
            .and_then(|name| ledger.paths().lookup(name.as_bytes()))
            .is_some_and(|id| self.trees.all.contains(&id))
    }

    /// The listing paths below a followed root, as they are on disk now.
    pub(crate) fn reached(&self, ledger: &Ledger, dir: Directory) -> io::Result<Vec<String>> {
        let Some(Some(tree)) = self.trees.roots.get(&dir) else {
            return Ok(Vec::new());
        };
        tree.dirs
            .iter()
            .map(|&id| Ok(listing(bare(ledger, Some(id))?)))
            .collect()
    }

    /// 032-1220. Everything that a test lists, also below a recursive read, to
    /// compare with a later moment: no event tells of a name in a folder that
    /// git ignores. None proves nothing, as when a folder changed just now.
    /// Each folder is opened once (032-1306): from the root each time, 7,000 of
    /// them cost a third of the look that this is asked before.
    pub(crate) fn there(&self, ledger: &Ledger) -> Option<Vec<There>> {
        // Behind such a name only a pass finds what is there.
        if self.unread().next().is_some() {
            return None;
        }
        let root = Root::open(&self.repo.root).ok()?;
        let dirs = self.views.keys().chain(self.trees.roots.keys());
        let names = dirs.map(|&dir| Some(Path::new(bare(ledger, dir).ok()?)));
        there(&root, &names.collect::<Option<Vec<_>>>()?, |_| ())
    }

    /// Did the last pass list every directory a recursive read reaches?
    pub(crate) fn whole(&self, dir: Directory) -> bool {
        matches!(self.trees.roots.get(&dir), Some(Some(tree)) if tree.whole)
    }

    /// Has this whole tree a link? Its listings do not say what it led to before.
    pub(crate) fn linked(&self, dir: Directory) -> bool {
        matches!(self.trees.roots.get(&dir), Some(Some(tree)) if tree.linked)
    }

    pub(super) fn observe_views(
        &self,
        threads: Threads,
        root: &Root,
        ledger: &mut Ledger,
        revision: &Staged,
        pinned: Option<&Walk>,
        now: u64,
    ) -> io::Result<Observed> {
        let affected = Affected::by(ledger, revision)?;
        let mut looks = Looks {
            root,
            views: Views::new(),
            ahead: HashMap::new(),
            restless: &self.restless,
            frees: self.frees.then_some(now),
            found: vec![],
        };
        // The ordinary file walk already inspected these parents.
        let at = self.views_at.min(revision.created_at());
        let keep = |dir: &Directory| {
            // A moving pass skips final verification, so its early stats
            // prove nothing. The visits below verify their own.
            let walk = pinned.filter(|_| !root.moving)?;
            let path = ledger.paths().resolve((*dir)?)?;
            let stat = walk.parent(root, super::path(path))?;
            self.views[dir].as_ref()?.holds(stat, at).then_some(())
        };
        let (kept, mut read): (Vec<_>, Vec<_>) = self
            .views
            .keys()
            .copied()
            .filter(|dir| !self.restless.hides(*dir))
            .partition(|dir| keep(dir).is_some());
        let mut keep = |kept: Vec<Directory>| {
            let views = kept.into_iter().map(|dir| (dir, self.views[&dir].clone()));
            looks.views.extend(views);
        };
        keep(kept);
        if pinned.is_some() {
            // And of the others each one that it did not come to (032-1385).
            keep(settled(
                threads,
                root,
                ledger,
                &self.views,
                read.clone(),
                at,
            ));
            read.retain(|dir| !looks.views.contains_key(dir));
        }
        looks.look_ahead(threads, ledger, &read);
        let written = Affected::around(ledger, revision)?;
        let mut moved = BTreeSet::new();
        let mut first = true;
        let mut roots = BTreeMap::new();
        for (&dir, old) in &self.trees.roots {
            let tree = match old {
                Some(old) if old.oversized => old.clone(),
                _ => looks.follow(ledger, dir)?,
            };
            // A link's target can become a directory without moving a view.
            if old.as_ref().is_some_and(|old| *old != tree) {
                moved.insert(dir);
                first = false;
            }
            roots.insert(dir, Some(tree));
        }
        let trees = Trees::new(roots);
        for (&dir, old) in &self.views {
            looks.look(ledger, dir)?;
            if *old != looks.views[&dir] || affected.contains(dir) {
                moved.insert(dir);
                first &= old.is_none();
                // The names of the worktree itself have a rule of their own, and a
                // file that an edit replaces moves its folder too.
                let listed = old.as_ref().is_some_and(Read::listed) && dir.is_some();
                if listed && !self.restless.hides(dir) && !written.contains(dir) {
                    let read = looks.views[&dir].clone().unwrap();
                    looks.found.push(Found::new(dir, read));
                }
            }
        }
        // A scratch directory that went away leaves with its tree. A new one
        // needs no entry in `moved`: the view of its parent changed.
        let mut views = looks.views;
        views.retain(|dir, _| {
            self.named.contains(dir) || dir.is_some_and(|id| trees.all.contains(&id))
        });
        let mut moved: Vec<_> = moved
            .into_iter()
            .map(|dir| Ok(listing(bare(ledger, dir)?)))
            .collect::<io::Result<_>>()?;
        sort_utf16(&mut moved);
        Ok(Observed {
            whole_top: moved.iter().any(|name| name == "./"),
            views,
            trees,
            moved,
            first,
            found: looks.found,
        })
    }

    pub(super) fn view_of(&self, ledger: &Ledger, listing: &str) -> Option<&Read> {
        let name = directory(listing).ok()?;
        let id = if name.is_empty() {
            None
        } else {
            Some(ledger.paths().lookup(name.as_bytes())?)
        };
        self.views.get(&id)?.as_ref()
    }
}
