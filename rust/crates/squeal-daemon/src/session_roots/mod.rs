//! Private shell routes. Saved digests select, but never extend, the caller's allowlist.
mod files;
mod gate;
mod live;
pub use live::LiveRoots;
mod paths;

pub use gate::fast_gate;

use crate::scratch::Scratch;
use files::{Directory, Key};
use sha2::{Digest, Sha256};
use squeal_hooks::{
    Harness,
    shell::{Location, Roots},
};
use squeal_json::JsString;
use squeal_store::layout;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Instant;

pub const MAX_ROOTS: usize = 32;
type Id = [u8; 32];

fn require(ok: bool) -> io::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid private session route",
        ))
    }
}

struct Binding {
    location: Location,
    scratch: Scratch,
    id: Id,
}

impl Binding {
    fn new(root: &Path, scratch: &Scratch) -> io::Result<Self> {
        paths::canonical(root)?;
        scratch.validate_root(root)?;
        let common = layout::resolve_common_dir(root)?.ok_or(io::ErrorKind::InvalidData)?;
        let text = |p: &Path| {
            p.to_str()
                .map(str::to_owned)
                .ok_or(io::ErrorKind::InvalidData)
        };
        let location = Location {
            root: text(root)?,
            common_dir: text(&common)?,
        };
        let id = identity(&location, scratch)?;
        Ok(Self {
            location,
            scratch: scratch.clone(),
            id,
        })
    }

    fn check(&self) -> io::Result<()> {
        let root = Path::new(&self.location.root);
        paths::canonical(root)?;
        self.scratch.validate_root(root)?;
        require(identity(&self.location, &self.scratch)? == self.id)
    }
}

// Include the worktree and its git entry, not only the common dir. The same paths
// may name a new checkout or a newly initialized scratch on the next invocation.
fn identity(at: &Location, scratch: &Scratch) -> io::Result<Id> {
    let root = Path::new(&at.root);
    let common = Path::new(&at.common_dir);
    let mut hash = Sha256::new();
    hash.update(at.root.as_bytes());
    hash.update([0]);
    hash.update(at.common_dir.as_bytes());
    for path in [
        root.to_owned(),
        root.join(".git"),
        layout::git_dir_of(root)?.ok_or(io::ErrorKind::InvalidData)?,
        common.to_owned(),
        if scratch.is_live() {
            scratch.lifetime_lock()?
        } else {
            common.join("squeal-dev/development-v1")
        },
    ] {
        let stat = path.symlink_metadata()?;
        require(!stat.is_symlink())?;
        hash.update(stat.dev().to_be_bytes());
        hash.update(stat.ino().to_be_bytes());
    }
    Ok(hash.finalize().into())
}

/// One invocation. No creation, store opens, engine lookup or ambient inputs.
pub struct SessionRoots {
    directory: Directory,
    cwd: PathBuf,
    harness: Harness,
    bindings: Vec<Binding>,
    error: Option<io::Error>,
}

impl SessionRoots {
    pub fn new(
        dir: &Path,
        cwd: &Path,
        harness: Harness,
        registered: &[(&Path, &Scratch)],
    ) -> io::Result<Self> {
        require(matches!(
            harness,
            Harness::ClaudeCode | Harness::Codex | Harness::Antigravity
        ))?;
        require(registered.len() <= MAX_ROOTS)?;
        paths::canonical(cwd)?;
        let directory = Directory::new(dir)?;
        let mut bindings = Vec::new();
        for &(root, scratch) in registered {
            let binding = Binding::new(root, scratch)?;
            require(!dir.starts_with(&binding.location.common_dir) && !root.starts_with(dir))?;
            require(
                !bindings
                    .iter()
                    .any(|b: &Binding| b.location.root == binding.location.root),
            )?;
            bindings.push(binding);
        }
        Ok(Self {
            directory,
            cwd: cwd.to_owned(),
            harness,
            bindings,
            error: None,
        })
    }

    /// A change of a route waits for its turn until `by`, not 250 ms.
    pub fn until(mut self, by: Instant) -> Self {
        self.directory.by = Some(by);
        self
    }

    /// Recheck both literal fields immediately before using the supplied scratch.
    pub fn lookup(&self, at: &Location) -> io::Result<&Scratch> {
        Ok(&self.binding(at)?.scratch)
    }

    fn binding(&self, at: &Location) -> io::Result<&Binding> {
        let binding = self
            .bindings
            .iter()
            .find(|b| b.location.root == at.root && b.location.common_dir == at.common_dir)
            .ok_or(io::ErrorKind::PermissionDenied)?;
        binding.check()?;
        Ok(binding)
    }

    /// The shell trait is best effort. Expose the first storage/validation error separately.
    pub fn take_error(&mut self) -> Option<io::Error> {
        self.error.take()
    }

    /// Only the live adapter can supply another candidate from a bound clone.
    fn retained(
        &mut self,
        key: &JsString,
        recover: impl FnOnce(&Self, Id) -> Option<Binding>,
    ) -> Option<Location> {
        self.attempt(|s| {
            let key = Key::new(s.harness, key)?;
            let Some(id) = s.directory.get(&key)? else {
                return Ok(None);
            };
            if let Some(binding) = s.bindings.iter().find(|b| b.id == id) {
                binding.check()?;
                return Ok(Some(binding.location.clone()));
            }
            let Some(binding) = recover(s, id) else {
                // An unfinished search does not justify opening a child at its parent.
                if s.directory.by.is_some_and(|by| Instant::now() >= by) {
                    return Err(io::ErrorKind::TimedOut.into());
                }
                return Ok(None);
            };
            require(binding.id == id && s.bindings.len() < MAX_ROOTS)?;
            let at = binding.location.clone();
            s.bindings.push(binding);
            Ok(Some(at))
        })
    }

    fn attempt<T: Default>(&mut self, f: impl FnOnce(&mut Self) -> io::Result<T>) -> T {
        f(self).unwrap_or_else(|e| {
            self.error.get_or_insert(e);
            T::default()
        })
    }
}

impl Roots for SessionRoots {
    fn locate(&mut self, cwd: &JsString) -> Option<Location> {
        self.attempt(|s| {
            let path = paths::resolve(
                &s.cwd,
                Path::new(cwd.as_str().ok_or(io::ErrorKind::InvalidInput)?),
            )?;
            let Some(root) = paths::nearest(&path)? else {
                return Ok(None);
            };
            let Some(binding) = s
                .bindings
                .iter()
                .find(|b| root.as_os_str() == Path::new(&b.location.root).as_os_str())
            else {
                return Ok(None);
            };
            binding.check()?;
            Ok(Some(binding.location.clone()))
        })
    }

    fn get(&mut self, key: &JsString) -> Option<Location> {
        self.retained(key, |_, _| None)
    }

    fn set(&mut self, key: &JsString, at: &Location) {
        self.attempt(|s| {
            s.directory
                .update(&Key::new(s.harness, key)?, Some(s.binding(at)?.id))
        });
    }

    fn forget(&mut self, key: &JsString) {
        self.attempt(|s| s.directory.update(&Key::new(s.harness, key)?, None));
    }
}
