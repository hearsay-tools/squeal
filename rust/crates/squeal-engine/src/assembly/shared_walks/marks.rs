//! Which walks this worktree has made itself, for its next daemon (032-1413).
//! Each start took every walk over again and then confirmed it again, in each
//! worktree: 70 s of processor time for 2,956 test files.
//!
//! A mark is one digest of all that the confirmation rests on, so a change of
//! any of it gives another mark, and that walk is confirmed again:
//! - the worktree: its path, its folder and its `.git`. One that was removed and
//!   made again at the same path is another one;
//! - Node, and the packages that the manifests name, by the manifest of each;
//! - the `WalkScope` and the `WalkPrint`, as read here now: the settings, the
//!   lockfile, the linked packages, the version of Squeal, and each file;
//! - the list itself, as it was taken over now.
//!
//! What cannot be read gives no mark. Nor does a project whose own plugin can
//! lead an import by something that none of these tells (`Project::doubted`), nor a
//! list whose sources do not tell what they name (`Printed::sure`).
use super::{
    Project, WalkPrint, WalkScope,
    print::{Digest, there},
    texts,
};
use squeal_keys::{digest::sha256, packages::RunnerPackages};
use squeal_wire::runner::{Closure, FileImports};
use std::{
    collections::{BTreeSet, HashMap},
    fs,
    os::unix::fs::MetadataExt,
    path::Path,
    sync::Arc,
};

/// That this worktree has made this very walk in this very state.
pub type WalkMark = [u8; 32];

/// Another one whenever a mark is made of something else.
const FORMAT: &[u8] = b"squeal walk made here 1\n";

/// No mark is made or believed. An import can lead elsewhere by a file that the
/// print does not name: `../rates` led to what `rates/package.json` names, and a new
/// `rates.mjs` wins. Only the runner, asked again after each start, finds that.
/// The unit tests still hold what a mark rests on.
const BELIEVED: bool = cfg!(test);

/// What the marks of a worktree have in common.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Here {
    worktree: Digest,
    /// By project. Those whose packages cannot be told have none, nor those in
    /// which a mark proves nothing.
    packages: HashMap<String, Digest>,
}

impl Here {
    /// `node` says which Node makes the walks.
    pub fn look(root: &Path, node: &str, projects: &[Project]) -> Option<Self> {
        let sure = projects.iter().filter(|p| BELIEVED && !p.doubted);
        let of = |p: &Project| Some((p.name.clone(), packages(root, &p.folder)?));
        Some(Self {
            worktree: texts([&*worktree(root)?, node]),
            packages: sure.filter_map(of).collect(),
        })
    }
}

/// The marks of several walks. Test files share their modules, so each of those
/// is read once.
pub(super) struct Marks<'a> {
    here: &'a Here,
    modules: HashMap<*const FileImports, (Arc<FileImports>, Digest)>,
}

impl<'a> Marks<'a> {
    pub fn of(here: &'a Here) -> Self {
        Self {
            here,
            modules: HashMap::new(),
        }
    }

    pub fn mark(
        &mut self,
        scope: &WalkScope,
        print: &WalkPrint,
        walk: &Closure,
    ) -> Option<WalkMark> {
        let packages = self.here.packages.get(&walk.test_file.project)?;
        let list = self.list(walk)?;
        let parts: [&[u8]; 6] = [FORMAT, &self.here.worktree, packages, scope, print, &list];
        Some(sha256(&parts))
    }

    /// Every field is named here, so a new one has to be thought of.
    fn list(&mut self, walk: &Closure) -> Option<Digest> {
        let Closure {
            test_file,
            paths,
            packages: Some(packages),
            imports: Some(imports),
            globs: None,
            own_walk: false,
        } = walk
        else {
            return None;
        };
        let RunnerPackages {
            imports: led,
            builtins,
            runner,
        } = packages;
        let mut parts = vec![
            texts([&*test_file.project, &*test_file.path]),
            texts(paths.iter().map(|p| &**p)),
            texts(builtins.iter().map(String::as_str)),
        ];
        for list in [led, runner] {
            let mut names = vec![];
            for p in list {
                let kind = if p.manifest { "manifest" } else { "code" };
                names.extend([&*p.from, p.name.as_str()?, kind]);
            }
            parts.push(texts(names));
        }
        parts.extend(imports.iter().map(|module| self.module(module)));
        Some(sha256(&[parts.as_flattened()]))
    }

    fn module(&mut self, module: &Arc<FileImports>) -> Digest {
        let known = self.modules.entry(Arc::as_ptr(module));
        // The copy keeps the address its own.
        let made = || {
            let FileImports {
                path,
                sha1,
                static_paths,
                dynamic,
            } = &**module;
            let parts = [
                texts([&**path, sha1.as_str()]),
                texts(static_paths.iter().map(|p| &**p)),
                texts(dynamic.iter().map(|p| &**p)),
            ];
            (module.clone(), sha256(&[parts.as_flattened()]))
        };
        known.or_insert_with(made).1
    }
}

/// What tells this worktree from any other one, also from a later one at its
/// path. The marks of the first worktree of a clone are in its own `.git`.
fn worktree(root: &Path) -> Option<String> {
    let root = fs::canonicalize(root).ok()?;
    let (folder, git) = (fs::metadata(&root).ok()?, root.join(".git"));
    let meta = fs::symlink_metadata(&git).ok()?;
    let made = match () {
        // Git writes it once, when it makes the worktree.
        () if meta.is_file() => {
            let text = fs::read_to_string(&git).ok()?;
            format!("{} {} {text}", meta.ctime(), meta.ctime_nsec())
        }
        () if meta.is_dir() => "of the clone".into(),
        () => return None,
    };
    let path = root.to_str()?;
    Some(format!("{path}\0{} {} {made}", folder.ino(), meta.ino()))
}

/// Vitest, Vite and the packages that a manifest of the project names, from its
/// folder up to the root, each by the bytes of its own manifest. The lockfile
/// does not tell of one that was put there by hand.
fn packages(root: &Path, folder: &str) -> Option<Digest> {
    let folders: Vec<_> = Path::new(folder).ancestors().collect();
    let mut names = BTreeSet::from(["vite".to_owned(), "vitest".to_owned()]);
    for dir in &folders {
        let manifest = fs::read_to_string(root.join(dir).join("package.json"));
        let Some(text) = there(manifest).ok()? else {
            continue;
        };
        let json = squeal_json::parse(&text).ok()?;
        for field in ["dependencies", "devDependencies", "optionalDependencies"] {
            for (name, _) in json[field].as_object().into_iter().flat_map(|o| o.iter()) {
                names.insert(name.as_str()?.to_owned());
            }
        }
    }
    let mut said = vec![];
    for name in names {
        for dir in &folders {
            let at = root.join(dir).join("node_modules").join(&name);
            let at = at.join("package.json");
            let Some(bytes) = there(fs::read(&at)).ok()? else {
                continue;
            };
            let real = fs::canonicalize(&at).ok()?;
            // The print has the packages that are folders of this worktree.
            if real
                .components()
                .any(|part| part.as_os_str() == "node_modules")
            {
                said.push(dir.to_str()?.to_owned());
                said.push(name);
                said.push(squeal_keys::digest::sha1_hex(&[&bytes]));
            }
            break;
        }
    }
    Some(texts(said.iter().map(String::as_str)))
}
