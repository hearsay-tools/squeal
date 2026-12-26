//! 032-613: packages that are a link to a folder outside the worktree (npm
//! `file:` and `npm link`, pnpm `link:`). The lockfile names the folder, not
//! what is in it, and no source of this worktree covers it.
use super::{Copied, Found, Install, InstallSource, ancestors, lockfile_in, read_install};
use crate::digest::sha256_text;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::io;
use std::rc::Rc;

/// What one read of an install finds outside, each folder and each install
/// there once: the packages of a workspace share theirs, and link to each other.
#[derive(Default)]
struct Outside {
    folders: RefCell<HashMap<String, Folder>>,
    /// By the folder that the search for a lockfile began or passed.
    lockfiles: RefCell<HashMap<String, Option<Rc<Found>>>>,
    /// By the lockfile, none for a folder without packages.
    installs: RefCell<HashMap<Option<Lock>, Rc<Other>>>,
}

/// The folder and the name of a lockfile.
type Lock = (String, &'static str);

/// The digest of the files, and the install that the folder uses.
type Folder = (Rc<str>, Rc<Other>);

type Reached = (String, Rc<BTreeSet<String>>);

struct Other {
    fingerprint: String,
    /// The folders that packages in it are links to.
    links: Vec<String>,
    /// The digest of all that these lead to, and which folders that are.
    reached: OnceCell<Reached>,
}

/// Where a linked package is, and the folders that it links to in turn. Its
/// digest has the files of all.
#[derive(Clone)]
pub(super) struct Place {
    dir: String,
    reached: Rc<BTreeSet<String>>,
}

impl Place {
    pub fn holds(&self, file: &str) -> bool {
        (ancestors(file).skip(1)).any(|dir| dir == self.dir || self.reached.contains(dir))
    }
}

#[derive(Default, Clone)]
pub(super) struct Linked {
    outside: Rc<Outside>,
    /// Set while the install of a linked folder is read: its own links are
    /// folders of the same set, not part of its fingerprint.
    next: Option<Rc<RefCell<Vec<String>>>>,
}

impl Install<'_> {
    /// `path` is where a package is installed, and `id` the lockfile's name
    /// for it. Any package that does not lead out of the worktree adds nothing.
    pub(super) fn link(&self, copied: &mut Copied, id: &str, path: &str) -> io::Result<()> {
        self.source.linked(&self.path(path), &mut |dir, outside| {
            if stored(dir) || self.holds(dir)? {
                return Ok(());
            }
            if let Some(next) = &self.linked.next {
                next.borrow_mut().push(dir.to_owned());
                return Ok(());
            }
            let (digest, reached) = self.linked.outside.digest(outside, dir)?;
            let place = Place {
                dir: dir.to_owned(),
                reached,
            };
            copied.set(id, digest, place);
            Ok(())
        })
    }

    /// Whether the folder is in this install's own `node_modules`, which can be
    /// a link itself (032-603). Then each of its packages is outside.
    fn holds(&self, dir: &str) -> io::Result<bool> {
        if self.modules.get().is_none() {
            let mut real = None;
            let modules = self.path("node_modules");
            self.source.linked(&modules, &mut |dir, _| {
                real = Some(format!("{dir}/"));
                Ok(())
            })?;
            let _ = self.modules.set(real);
        }
        let modules = self.modules.get().and_then(Option::as_ref);
        Ok(modules.is_some_and(|modules| dir.starts_with(modules)))
    }
}

/// Whether the folder is a package in some store of pnpm's. Its path there names
/// what is in it, except for one that came from a folder.
fn stored(dir: &str) -> bool {
    (dir.rsplit_once("/node_modules/.pnpm/"))
        .is_some_and(|(_, package)| !package.contains("@file+"))
}

impl Outside {
    /// The folder and all that its install links to, each folder once. The
    /// place of a folder is in no digest.
    fn digest(&self, source: &dyn InstallSource, dir: &str) -> io::Result<Reached> {
        let (files, install) = self.folder(source, dir)?;
        let (reached, folders) = self.reached(source, &install)?;
        let fingerprint = &install.fingerprint;
        let digest = sha256_text(&format!("{files}\0{fingerprint}\0{reached}"));
        Ok((digest, folders))
    }

    fn reached(&self, source: &dyn InstallSource, from: &Rc<Other>) -> io::Result<Reached> {
        if let Some(known) = from.reached.get() {
            return Ok(known.clone());
        }
        let (mut seen, mut pieces) = (BTreeSet::new(), vec![]);
        let mut installs = vec![Rc::clone(from)];
        let mut at = 0;
        while let Some(install) = installs.get(at).cloned() {
            at += 1;
            for dir in &install.links {
                if !seen.insert(dir.clone()) {
                    continue;
                }
                let (files, uses) = self.folder(source, dir)?;
                pieces.push(format!("{files}\0{}", uses.fingerprint));
                if !installs.iter().any(|known| Rc::ptr_eq(known, &uses)) {
                    installs.push(uses);
                }
            }
        }
        pieces.sort();
        let reached = (sha256_text(&pieces.join("\0")), Rc::new(seen));
        Ok(from.reached.get_or_init(|| reached).clone())
    }

    fn folder(&self, source: &dyn InstallSource, dir: &str) -> io::Result<Folder> {
        if let Some(known) = self.folders.borrow().get(dir) {
            return Ok(known.clone());
        }
        let files = source.folder(dir)?.into();
        let found = self.lockfile(source, dir)?;
        let folder = (files, self.install(source, found.as_deref())?);
        (self.folders.borrow_mut()).insert(dir.to_owned(), folder.clone());
        Ok(folder)
    }

    fn lockfile(&self, source: &dyn InstallSource, dir: &str) -> io::Result<Option<Rc<Found>>> {
        let (mut passed, mut found) = (vec![], None);
        for dir in ancestors(dir) {
            if let Some(known) = self.lockfiles.borrow().get(dir) {
                found = known.clone();
                break;
            }
            passed.push(dir.to_owned());
            found = lockfile_in(source, dir)?.map(Rc::new);
            if found.is_some() {
                break;
            }
        }
        let all = passed.into_iter().map(|dir| (dir, found.clone()));
        self.lockfiles.borrow_mut().extend(all);
        Ok(found)
    }

    fn install(&self, source: &dyn InstallSource, found: Option<&Found>) -> io::Result<Rc<Other>> {
        let place = found.map(|f| (f.base.clone(), f.path));
        if let Some(known) = self.installs.borrow().get(&place) {
            return Ok(Rc::clone(known));
        }
        let next = Rc::default();
        let linked = Linked {
            next: Some(Rc::clone(&next)),
            ..Linked::default()
        };
        let fingerprint = read_install(source, found, linked)?.fingerprint;
        let install = Rc::new(Other {
            fingerprint,
            links: next.take(),
            reached: OnceCell::new(),
        });
        (self.installs.borrow_mut()).insert(place, Rc::clone(&install));
        Ok(install)
    }
}
