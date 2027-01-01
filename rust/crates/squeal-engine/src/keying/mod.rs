//! Content keys from an acknowledged worktree and a complete host observation.
pub(crate) mod changes;
mod forget;
mod identity;
pub(crate) mod ids;
mod index;
mod instead;
mod led;
mod linked;
mod modules;
mod names;
mod nowhere;
mod observed;
mod plan;
mod policy;
mod reads;

use crate::{
    listing::Listing,
    paths::PathId,
    revision::{Content, Ledger},
};
pub use identity::{Identity, Producer, ci_mode};
pub use index::KeyedGit;
pub use index::{ClosureList, FileKey, Impact, Index, Pack, Packed, ProjectKey};
pub(crate) use index::{Commit, Config, Head, Lazy, NO_HEAD};
pub use modules::Imports;
pub(crate) use names::walks;
pub(crate) use nowhere::News;
pub use observed::GlobListings;
pub(crate) use observed::Growth;
use observed::Observed;
use plan::Plan;
use squeal_json::Object;
use squeal_store::repos::TestFileRef;
use squeal_wire::runner::{Closure, Environment};
use std::{collections::BTreeSet, io, sync::Arc};

/// One complete local observation. No stored or tentative walks.
pub struct Observation<'a> {
    pub policy: &'a Object,
    /// Exactly one binding per discovered project. Order is immaterial.
    pub producers: &'a [(String, Producer)],
    pub environments: &'a [Environment],
    pub closures: &'a [Closure],
}

pub(crate) struct OtherMachine {
    pub actual: squeal_remote::remote_key::MachineCore,
    pub key: Option<String>,
}
pub(crate) type Others = std::collections::HashMap<TestFileRef, OtherMachine>;

type Directory = Option<PathId>; // None is the worktree root.
type Id = (String, PathId);

#[derive(Default)]
pub struct Keying {
    live: Arc<()>,
    memo: reads::Memo,
    modules: modules::Modules,
    declared: BTreeSet<PathId>,
    extras: BTreeSet<PathId>,
    waiting: Option<u64>,
    /// An environment or a walk names a listing that `waiting` asked for.
    answered: bool,
    observed: Observed,
    names: names::Names,
    selection: policy::Selection,
    /// Reads of selected files that came since the last key step (`foresee`).
    news: BTreeSet<PathId>,
    /// The same of folders that they list, and list with all below them.
    folders: BTreeSet<Directory>,
    trees: BTreeSet<Directory>,
    /// How often this made an index. Diagnostic only.
    pub(crate) steps: u64,
}

fn invalid(reason: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason.into())
}

fn path(ledger: &Ledger, id: PathId) -> io::Result<&str> {
    str::from_utf8(ledger.paths().require(id)?).map_err(io::Error::other)
}

fn marker(ledger: &Ledger, dir: Directory) -> io::Result<String> {
    Ok(match dir {
        None => "./".into(),
        Some(id) => format!("{}/", path(ledger, id)?),
    })
}

fn directory(ledger: &Ledger, listing: &str) -> io::Result<Directory> {
    if listing == "./" {
        return Ok(None);
    }
    let name = listing
        .strip_suffix('/')
        .ok_or_else(|| invalid("missing listing marker"))?;
    ledger
        .paths()
        .lookup(name.as_bytes())
        .map(Some)
        .ok_or_else(|| invalid(format!("unregistered listing {listing}")))
}

/// Whether a walk or an environment names a folder that no look has seen yet.
fn walks_name_new(
    ledger: &Ledger,
    listing: &Listing,
    environments: &[Environment],
    closures: &[Closure],
) -> bool {
    let new = |name: &str| !listing.looked_at(ledger, name);
    let files = environments.iter().flat_map(|e| &e.runner.files);
    let paths = closures.iter().flat_map(|c| &c.paths);
    let globs = closures.iter().flat_map(|c| c.globs.iter().flatten());
    let mut names = files.map(|f| &**f).chain(paths.map(|p| &**p));
    let mut listed = globs.flat_map(|g| &g.directories);
    names.any(|n| n.ends_with('/') && new(n)) || listed.any(|dir| new(&format!("{dir}/")))
}

impl Keying {
    /// Newly expanded runtime markers only. Reported directories travel with the report.
    pub fn listing_delta(&self, ledger: &Ledger) -> io::Result<Vec<(TestFileRef, Vec<String>)>> {
        self.observed
            .expansions
            .iter()
            .map(|((project, test), dirs)| {
                let file = TestFileRef::new(project, path(ledger, *test)?);
                let markers = dirs
                    .iter()
                    .map(|&id| marker(ledger, id))
                    .collect::<io::Result<_>>()?;
                Ok((file, markers))
            })
            .collect()
    }

    pub(crate) fn exact_inputs(&self) -> impl Iterator<Item = PathId> + '_ {
        self.extras.iter().copied()
    }

    pub(crate) fn observed_path(&self, ledger: &Ledger, file: &TestFileRef, path: PathId) -> bool {
        ledger
            .paths()
            .lookup(file.path.as_bytes())
            .and_then(|test| self.observed.files.get(&(file.project.clone(), test)))
            .is_some_and(|reads| reads.paths.contains(&path))
    }

    /// The runs of this file are known to read this, so its key has it. A file
    /// that was only read, and is loaded now, brings more names (`instead.rs`).
    pub(crate) fn recorded(
        &self,
        ledger: &Ledger,
        file: &TestFileRef,
        path: &str,
        loaded: bool,
    ) -> bool {
        let id = |name: &str| ledger.paths().lookup(name.as_bytes());
        id(path).zip(id(&file.path)).is_some_and(|(path, test)| {
            let reads = self.observed.files.get(&(file.project.clone(), test));
            reads.is_some_and(|r| r.paths.contains(&path) && (!loaded || r.modules.contains(&path)))
        })
    }

    /// The pass now due looks at some directories for the first time, and no
    /// runner named one of them itself. That look says nothing about a walk or
    /// a list of files made before it (032-525). A glob is a reason to ask for
    /// the walks with it: see `globbing`.
    pub fn awaits_own_look(&self, ledger: &Ledger) -> bool {
        self.waiting == Some(ledger.epoch()) && !self.answered
    }

    /// Retire the last selection on host loss, policy replacement or failed reads.
    pub fn invalidate(&mut self) {
        self.live = Arc::new(());
    }

    /// Whether a key step now would make `index` again. The caller has just
    /// compared the ledger with the disk.
    pub(crate) fn stands(
        &self,
        index: &Index,
        ledger: &Ledger,
        listing: &Listing,
        read: &Observation<'_>,
    ) -> io::Result<bool> {
        Ok(self.selection.stands(listing)? && index.stands(ledger, listing, read)?)
    }

    /// Call it before the look that every key step needs. The names that came
    /// from runs are registered for that look, so the plan made after it finds
    /// them observed. Without this it is made for all files, only to find that
    /// they were not, and made again after one more look (032-1220). What it
    /// does not foresee goes that way as before, and so does a name that the
    /// plan has no use for, once. True if there is something new to look at.
    pub(crate) fn foresee(
        &mut self,
        ledger: &mut Ledger,
        listing: &mut Listing,
        environments: &[Environment],
        closures: &[Closure],
    ) -> io::Result<bool> {
        let mut new = false;
        // A runner can have listed a folder before the first look at it, and
        // seen others there. The plan then finds that nobody looked and asks
        // for new walks too (`globbing`). So leave all folders to the plan.
        let folders = !self.folders.is_empty() || !self.trees.is_empty();
        if folders && !walks_name_new(ledger, listing, environments, closures) {
            // The names of the worktree itself are in every look.
            for dir in std::mem::take(&mut self.folders).into_iter().flatten() {
                let name = marker(ledger, Some(dir))?;
                new |= !listing.followed(ledger, &name) && listing.name(ledger, &name)?;
            }
            for dir in std::mem::take(&mut self.trees) {
                new |= listing.follow(dir);
            }
        }
        let mut extras = self.extras.clone();
        for id in std::mem::take(&mut self.news) {
            let (name, held) = self.names.of(ledger, id)?;
            let text = self.names.text(name);
            // As the plan leaves them out.
            let file = held && !reads::of_git(text);
            if file && (!self.names.package(name) || listing.ignores(text)) {
                extras.insert(id);
            }
        }
        if extras != self.extras {
            listing.set_extras(&extras.iter().copied().collect::<Vec<_>>());
            self.extras = extras;
            new = true;
        }
        if !new {
            return Ok(false);
        }
        // A listing that an earlier step asked for can still be due.
        self.answered &= self.waiting == Some(ledger.epoch());
        self.waiting = Some(ledger.epoch());
        Ok(true)
    }

    /// None means register then run a full Listing pass and await its acknowledgement.
    /// Do not keep using the previous index on either None or error.
    pub fn refresh(
        &mut self,
        ledger: &mut Ledger,
        listing: &mut Listing,
        read: &Observation<'_>,
    ) -> io::Result<Option<Index>> {
        self.refresh_for(ledger, listing, read, &mut [], true)
    }
    /// Not `whole`: `read` has the closures of a first part alone. What the
    /// other tests read stays an input until the whole listing says otherwise,
    /// or each ignored file of theirs would count as gone, and later as new
    /// (032-775).
    pub(crate) fn refresh_for(
        &mut self,
        ledger: &mut Ledger,
        listing: &mut Listing,
        read: &Observation<'_>,
        others: &mut [&mut Others],
        whole: bool,
    ) -> io::Result<Option<Index>> {
        self.invalidate();
        if ledger.head().is_none() || self.waiting == Some(ledger.epoch()) {
            return Ok(None);
        }
        let plan = Plan::new(
            ledger,
            listing,
            read,
            &mut self.observed,
            &mut self.names,
            &mut self.selection,
            (&mut self.modules, &self.memo),
        )?;
        let mut extras = BTreeSet::new();
        let mut unobserved = listing.declare(&self.selection.reach);
        let mut answered = false;
        let declared = plan.policy.members(ledger)?;
        for input in plan.inputs(&self.names) {
            let name = self.names.text(input);
            if self.names.is_top(input) {
                listing.name_top();
            } else if self.names.listing(input) {
                // What a tree reaches is observed as long as it is there.
                if !listing.followed(ledger, name) && listing.name(ledger, name)? {
                    unobserved = true;
                    answered |= plan.answered.contains(input);
                }
            } else if !reads::of_git(name) {
                extras.insert(ledger.intern(name.as_bytes())?);
            }
        }
        for dir in plan.trees() {
            unobserved |= listing.follow(dir);
        }
        if !whole {
            extras.extend(&self.extras);
            extras.extend(ledger.unverified());
        }
        self.news.clear(); // The plan has them.
        self.folders.clear();
        self.trees.clear();
        if extras != self.extras || declared != self.declared || unobserved {
            listing.set_extras(&extras.iter().copied().collect::<Vec<_>>());
            self.declared = declared;
            self.extras = extras;
            self.waiting = Some(ledger.epoch());
            self.answered = answered;
            return Ok(None);
        }
        self.waiting = None;
        self.steps += 1;
        for &id in &extras {
            if ledger.hash(id) == Content::Unknown {
                return Err(invalid(format!("no observation of {}", path(ledger, id)?)));
            }
        }
        let unmatched = plan.policy.unmatched(read);
        let runtime_notes = plan.policy.runtime_notes();
        let mut index = reads::build(
            ledger,
            listing,
            plan,
            Arc::downgrade(&self.live),
            others,
            &self.names,
            (&mut self.memo, whole),
        )?;
        index.unmatched = unmatched;
        index.runtime_notes = runtime_notes;
        Ok(Some(index))
    }
}

/// Whether a file that a run read, and that the runner did not name as a
/// module, counts as one. node:test and pytest report nothing but what a test
/// loads. Jest reads its modules like data, so there the name has to say it.
pub(crate) fn loads(runner: &str, name: Option<&[u8]>) -> bool {
    const MODULES: [&[u8]; 8] = [b"js", b"cjs", b"mjs", b"jsx", b"ts", b"cts", b"mts", b"tsx"];
    match runner {
        "node-test" | "pytest" => true,
        "jest" => name
            .and_then(|n| n.rsplit(|&b| b == b'.').next())
            .is_some_and(|end| MODULES.contains(&end)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn what_a_runner_only_read_is_code_where_it_cannot_say_more() {
        for (runner, name, code) in [
            ("node-test", "data.json", true),
            ("pytest", "helper.py", true),
            ("jest", "src/cart.tsx", true),
            ("jest", "data.json", false),
            ("vitest", "src/cart.ts", false),
        ] {
            assert_eq!(
                super::loads(runner, Some(name.as_bytes())),
                code,
                "{runner} {name}"
            );
        }
    }

    /// A name that a run only read brings no others with it. Loaded as a module
    /// it does, and the key of before does not have them (032-1031).
    #[test]
    fn a_file_that_was_only_read_is_not_recorded_as_loaded() {
        use super::*;
        use squeal_json::{array, object};
        let mut ledger = Ledger::default();
        let mut keying = Keying::default();
        let row = object! {
            "testFile" => object! {"project" => "app", "path" => "a.js"},
            "paths" => array!["data.json", "mod.js"], "modules" => array!["mod.js"],
            "directories" => array!["dir"]
        };
        let rows = object! {"observed" => array![row]};
        keying.learn(&mut ledger, &rows).unwrap();
        let mut asked = |test: &str, name: &str, loaded: bool| {
            ledger.intern(test.as_bytes()).unwrap();
            keying.recorded(&ledger, &TestFileRef::new("app", test), name, loaded)
        };
        assert!(asked("a.js", "data.json", false));
        assert!(asked("a.js", "mod.js", true) && asked("a.js", "mod.js", false));
        assert!(!asked("a.js", "data.json", true));
        assert!(!asked("b.js", "mod.js", true), "another test's");
        for name in ["other.js", "dir", "../mod.js", ""] {
            assert!(!asked("a.js", name, false), "{name}");
        }
    }
}
