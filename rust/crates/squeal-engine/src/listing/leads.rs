//! The places in the project that git does not describe (032-880): checkouts
//! nested in it, and links that lead outside. Nothing tells of an edit behind
//! such a link, so a test that loads a module there keeps no result. A runner
//! names a module by its real path, whatever name it was asked for by.
use super::Listing;
use crate::revision::Ledger;
use std::{
    env, fs,
    path::{Path, PathBuf},
};

pub(crate) struct Leads {
    root: PathBuf,
    /// Each link, and the real path of what it leads to.
    links: Vec<(String, PathBuf)>,
    inside: Vec<Inside>,
    checkout: bool,
}

/// A link that stays in the project, and the path there.
pub(crate) type Inside = (String, PathBuf);

/// Where a name behind a link is.
pub(crate) enum Place {
    /// The links on the way, and the path that they lead to.
    Inside(Vec<String>, String),
    /// The link that leads outside the project.
    Outside(String),
}

/// What a test loaded from outside the project.
pub(crate) enum Loaded {
    /// Why it keeps no result.
    Behind(String),
    /// No result either, unless its key follows these files with a package
    /// that a workspace folder, or another package, has as a link.
    Strange(Vec<String>),
}

impl Listing {
    /// A look at each link, submodule and ignored entry. What is deeper in an
    /// ignored folder is not found.
    pub(crate) fn leads(&self, ledger: &Ledger) -> Leads {
        let root = real(&self.repo.root).unwrap_or_else(|| self.repo.root.clone());
        let listed = self.rules.leading.iter();
        let listed = listed.filter_map(|&id| ledger.paths().resolve(id).map(super::path));
        let opaque = self.names.iter().flat_map(|n| &n.opaque);
        let (mut links, mut inside, mut checkout) = (vec![], vec![], false);
        for name in listed.chain(opaque.map(PathBuf::as_path)) {
            if name.components().any(|c| c.as_os_str() == "node_modules") {
                continue;
            }
            let path = root.join(name);
            match fs::symlink_metadata(&path) {
                Ok(m) if m.is_symlink() => {
                    let name = name.display().to_string();
                    let Some(to) = real(&path) else {
                        continue;
                    };
                    match to.strip_prefix(&root) {
                        Ok(to) => inside.push((name, to.into())),
                        Err(_) => links.push((name, to)),
                    }
                }
                Ok(m) if m.is_dir() => checkout |= nested(&path.join(".git")),
                _ => {}
            }
        }
        Leads {
            root,
            links,
            inside,
            checkout,
        }
    }
}

/// Another worktree of a repository is no part of the project.
fn nested(git: &Path) -> bool {
    let worktree = |text: String| {
        Path::new(text.trim())
            .parent()?
            .file_name()
            .map(|n| n == "worktrees")
    };
    match fs::symlink_metadata(git) {
        Ok(m) if m.is_file() => fs::read_to_string(git).ok().and_then(worktree) != Some(true),
        found => found.is_ok(),
    }
}

impl Leads {
    /// Not the link to a Python environment: that one has a key of its own, the
    /// same as if it were a folder here (032-925).
    pub fn any(&self) -> bool {
        self.checkout || self.links.iter().any(|(_, to)| !python(to))
    }
    pub fn leading(&self) -> bool {
        !self.links.is_empty() || !self.inside.is_empty()
    }
    /// None for a name that no link of the project leads to.
    pub fn place(&self, name: &str) -> Option<Place> {
        let named = |path: &str| {
            let has = |link: &str| path != link && within(path, Path::new(link));
            self.links.iter().any(|(link, _)| has(link)) || self.inside.iter().any(|l| has(&l.0))
        };
        if !named(name) {
            return None;
        }
        let below = |path: &Path, link: &str| path != Path::new(link) && path.starts_with(link);
        let (mut links, mut path) = (vec![], PathBuf::from(name));
        loop {
            let out = |(link, to): &&(String, PathBuf)| below(&path, link) && !python(to);
            if let Some((link, _)) = self.links.iter().find(out) {
                return Some(Place::Outside(link.clone()));
            }
            let mut inside = self.inside.iter();
            let Some((link, to)) = inside.find(|l| below(&path, &l.0) && !links.contains(&l.0))
            else {
                break;
            };
            path = to.join(path.strip_prefix(link).ok()?);
            links.push(link.clone());
        }
        let path = path.to_str()?.into();
        (!links.is_empty()).then_some(Place::Inside(links, path))
    }
    /// Those that git tells of.
    pub fn inside(&self) -> &[Inside] {
        &self.inside
    }
    /// Those in this folder of a nested repository. Its name ends with `/`.
    pub fn beside(&self, dir: &str) -> Vec<Inside> {
        let entries = fs::read_dir(self.root.join(dir)).into_iter().flatten();
        let links = entries.flatten().filter_map(|entry| {
            let link = entry.file_type().ok()?.is_symlink();
            let to = link.then(|| real(&entry.path())).flatten()?;
            let to = to.strip_prefix(&self.root).ok()?.into();
            Some((format!("{dir}{}", entry.file_name().to_str()?), to))
        });
        links.collect()
    }
    /// Why a test that loaded these keeps no result.
    pub fn why<'a>(&self, loaded: impl IntoIterator<Item = &'a String>) -> Option<Loaded> {
        self.links.first()?;
        let mut strange = vec![];
        for name in loaded {
            let file = Path::new(name);
            if let Some((link, _)) = self.links.iter().find(|(_, to)| file.starts_with(to)) {
                let why = format!("it loads {name}, a file behind the link {link}");
                return Some(Loaded::Behind(why));
            }
            // Another link can lead on from there. A file that the test made, or a
            // package, is not of that kind.
            if !self.package(file) && !file.starts_with(temp()) {
                strange.push(name.clone());
            }
        }
        (!strange.is_empty()).then_some(Loaded::Strange(strange))
    }
    /// Is it in a package that the root has installed as a link to its folder?
    fn package(&self, file: &Path) -> bool {
        file.ancestors().skip(1).any(|dir| {
            let text = fs::read_to_string(dir.join("package.json")).ok();
            let manifest = text.and_then(|t| squeal_json::parse(&t).ok());
            let name = manifest.and_then(|m| m["name"].as_str().map(String::from));
            let installed = |name| real(&self.root.join("node_modules").join(name));
            name.and_then(installed).is_some_and(|to| to == dir)
        })
    }
}

/// `Path::starts_with` for the name of an input. A plan asks it of each name for
/// each link, and both are normal, so their bytes are enough.
pub(crate) fn within(name: &str, dir: &Path) -> bool {
    let dir = dir.as_os_str().as_encoded_bytes();
    // Git ends the name of an ignored folder with one.
    let dir = dir.strip_suffix(b"/").unwrap_or(dir);
    let rest = name.as_bytes().strip_prefix(dir);
    dir.is_empty() || rest.is_some_and(|rest| rest.is_empty() || rest[0] == b'/')
}

fn python(to: &Path) -> bool {
    to.join("pyvenv.cfg").is_file()
}
fn temp() -> PathBuf {
    real(&env::temp_dir()).unwrap_or_else(env::temp_dir)
}
pub(super) fn real(path: &Path) -> Option<PathBuf> {
    fs::canonicalize(path).ok()
}

#[test]
fn a_name_is_within_a_folder_by_its_bytes_as_by_its_parts() {
    let names = [
        "a", "a/", "a/b", "a/b/", "ab", "ab/c", "./", "b/a", "a.b", "é/a",
    ];
    for name in names {
        for dir in ["", "a", "a/", "a/b", "ab", "b", "é", "a.b", "a/b/c"] {
            let parts = Path::new(name).starts_with(dir);
            assert_eq!(within(name, Path::new(dir)), parts, "{name} in {dir:?}");
        }
    }
}
