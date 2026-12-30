//! Shared files can move independently of the installed graph, even if a
//! dirty manifest stays dirty. Do not compare the whole worktree status.
use super::*;
use crate::revision::{Content, Disk, Source};

// Names searched upwards. Other explicitly configured files (including
// extended tsconfigs) are checked by their path. Install replay covers
// the hidden locks under node_modules and selected layout separately.
const NAMES: &[&str] = &[
    "package.json",
    "tsconfig.json",
    "tsconfig.spec.json",
    "tsconfig.base.json",
    "jsconfig.json",
    "package-lock.json",
    "npm-shrinkwrap.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "pnpm-workspace.yaml",
    "bun.lock",
    "bun.lockb",
    ".pnp.cjs",
    ".pnp.js",
];

impl WorktreeEngine {
    pub(in crate::assembly) fn shared_stands(
        &self,
        index: &Index,
        pass: &Pass,
        mut first: impl FnMut(PathId, &str) -> bool,
    ) -> io::Result<bool> {
        if !self.listing.same_checkout(pass)? {
            return Ok(false);
        }
        let mut disk = Disk::new(self.listing.root(), self.listing.format(), || 0)?;
        let mut shared = index.shared.clone();
        for id in self.listing.members().chain(self.keying.exact_inputs()) {
            let path =
                str::from_utf8(self.ledger.paths().require(id)?).map_err(io::Error::other)?;
            if (path.ends_with(".json") || !scan::bytes_alone(path))
                && !path.split('/').any(|p| p == "node_modules")
            {
                shared.insert(id);
            }
        }
        // The resolver can start at any input, not just at a test file.
        let paths = self.ledger.paths();
        let mut dirs = HashSet::new();
        for id in index.search_inputs().chain(index.shared.iter().copied()) {
            let path = str::from_utf8(paths.require(id)?).map_err(io::Error::other)?;
            if path.split('/').any(|p| p == "node_modules") {
                continue;
            }
            let mut dir = parent(path);
            while dirs.insert(dir) && !dir.is_empty() {
                dir = parent(dir);
            }
        }
        for dir in dirs {
            let known = |name: &str| {
                let file = if dir.is_empty() {
                    name.to_owned()
                } else {
                    format!("{dir}/{name}")
                };
                paths
                    .lookup(file.as_bytes())
                    .is_some_and(|id| shared.contains(&id))
            };
            if !disk.no_new_files(dir, NAMES, known)? {
                return Ok(false);
            }
        }
        for id in shared {
            let name = self.ledger.paths().require(id)?;
            let stat = disk.stat(name)?;
            let same = match (self.ledger.hash(id), stat) {
                (Content::Absent, None) => true,
                (Content::Unknown, None) => {
                    let path = str::from_utf8(name).map_err(io::Error::other)?;
                    first(id, path) && disk.missing(path)
                }
                (Content::Present(hash), Some(s)) => {
                    self.ledger.reuses(id, s)
                        || (disk.hash(name)?.as_deref() == Some(hash) && disk.stat(name)? == stat)
                }
                _ => false,
            };
            if !same {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}
