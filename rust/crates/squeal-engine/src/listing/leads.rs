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
    checkout: bool,
}

impl Listing {
    /// A look at each link, submodule and ignored entry. What is deeper in an
    /// ignored folder is not found.
    pub(crate) fn leads(&self, ledger: &Ledger) -> Leads {
        let root = real(&self.repo.root).unwrap_or_else(|| self.repo.root.clone());
        let listed = self.rules.leading.iter();
        let listed = listed.filter_map(|&id| ledger.paths().resolve(id).map(super::path));
        let opaque = self.names.iter().flat_map(|n| &n.opaque);
        let (mut links, mut checkout) = (vec![], false);
        for name in listed.chain(opaque.map(PathBuf::as_path)) {
            if name.components().any(|c| c.as_os_str() == "node_modules") {
                continue;
            }
            let path = root.join(name);
            match fs::symlink_metadata(&path) {
                Ok(m) if m.is_symlink() => {
                    let target = real(&path).filter(|to| !to.starts_with(&root));
                    links.extend(target.map(|to| (name.display().to_string(), to)));
                }
                Ok(m) if m.is_dir() => checkout |= nested(&path.join(".git")),
                _ => {}
            }
        }
        Leads {
            root,
            links,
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
        let python = |to: &Path| to.join("pyvenv.cfg").is_file();
        self.checkout || self.links.iter().any(|(_, to)| !python(to))
    }
    /// Why a test that loaded these keeps no result.
    pub fn why<'a>(&self, loaded: impl IntoIterator<Item = &'a String>) -> Option<String> {
        self.links.first()?;
        loaded.into_iter().find_map(|name| {
            let file = Path::new(name);
            let behind = self.links.iter().find(|(_, to)| file.starts_with(to));
            let place = match behind {
                Some((link, _)) => format!("behind the link {link}"),
                // Another link can lead on from there. A file that the test made, or a
                // package, is not of that kind.
                None if self.package(file) || file.starts_with(temp()) => return None,
                None => "outside the project".into(),
            };
            Some(format!("it loads {name}, a file {place}"))
        })
    }
    /// Is it in a package that is installed as a link to its folder?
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

fn temp() -> PathBuf {
    real(&env::temp_dir()).unwrap_or_else(env::temp_dir)
}
fn real(path: &Path) -> Option<PathBuf> {
    fs::canonicalize(path).ok()
}
