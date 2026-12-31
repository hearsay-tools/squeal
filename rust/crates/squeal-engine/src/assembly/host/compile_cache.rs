//! Node's compile cache for the test hosts of this machine (032-1311), as the
//! launcher of 0.1.812 gives it to its daemon and so to every host.
//!
//! It is added to a copy of the environment, at the start of a host. Neither a
//! key nor the look at the daemon's settings can see it. The hosts of Vitest and
//! node:test keep it from their tests (`src/core/env/compile-cache.ts`). That of
//! Jest does not, so it gets none.
use squeal_wire::HostRunner;
use std::{
    collections::BTreeMap,
    ffi::{OsStr, OsString},
    fs, io,
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering::Relaxed},
};

type Vars = BTreeMap<OsString, OsString>;

const CACHE: &str = "NODE_COMPILE_CACHE";
const OWN: &str = "SQUEAL_OWN_COMPILE_CACHE";
/// On the disk. A worktree takes about 2 MB with its own Vitest packages.
pub const MOST: u64 = 256 << 20;

/// Whether a host of this process got it since `grew` was asked.
static GIVEN: AtomicBool = AtomicBool::new(false);

/// Without a new host the folder is as it was. A daemon at rest reads nothing.
pub fn grew() -> bool {
    GIVEN.swap(false, Relaxed)
}

/// Not the folder of 0.1.812, which nothing ever empties. Node makes one below
/// it for each of its versions and each user.
pub fn folder(vars: &Vars) -> Option<PathBuf> {
    let given = |name| vars.get(OsStr::new(name)).filter(|v| !v.is_empty());
    let base = match given("XDG_CACHE_HOME") {
        Some(dir) => PathBuf::from(dir),
        None => Path::new(given("HOME")?).join(".cache"),
    };
    base.is_absolute().then(|| base.join("squeal/host-cache"))
}

/// What Node finds there it runs, so nobody else may write to it.
fn ready(dir: &Path) -> bool {
    let made = fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir);
    made.is_ok()
        && fs::metadata(dir).is_ok_and(|m| {
            m.uid() == rustix::process::geteuid().as_raw() && m.mode() & 0o322 == 0o300
        })
}

/// Only where the user named none. Without a usable folder a host starts as
/// without a cache.
pub(in crate::assembly) fn give(mut vars: Vars, runner: HostRunner, root: &Path) -> Vars {
    let kept_from_tests = matches!(runner, HostRunner::Vitest | HostRunner::NodeTest);
    if kept_from_tests
        && !vars.contains_key(OsStr::new(CACHE))
        && let Some(dir) = folder(&vars).filter(|dir| !dir.starts_with(root) && ready(dir))
    {
        vars.insert(CACHE.into(), dir.into());
        vars.insert(OWN.into(), "1".into());
        GIVEN.store(true, Relaxed);
    }
    vars
}

/// Node never removes anything there. Above `most` the oldest files go until
/// half is left. One that is still in use is written again at the next start.
pub fn trim(dir: &Path, most: u64, stop: impl Fn() -> bool) -> io::Result<()> {
    let mut files = vec![];
    let versions = match fs::read_dir(dir) {
        Ok(versions) => versions,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    for version in versions {
        let version = version?;
        if !version.file_type()?.is_dir() {
            continue;
        }
        for file in fs::read_dir(version.path())? {
            let file = file?;
            // A host may have replaced it meanwhile.
            if let Ok(meta) = file.metadata()
                && meta.is_file()
            {
                let changed = (meta.mtime(), meta.mtime_nsec());
                files.push((changed, meta.blocks() * 512, file.path()));
            }
        }
        if stop() {
            return Ok(());
        }
    }
    let mut left: u64 = files.iter().map(|(_, size, _)| size).sum();
    if left <= most {
        return Ok(());
    }
    files.sort_unstable();
    for (_, size, path) in files {
        if left <= most / 2 || stop() {
            break;
        }
        match fs::remove_file(path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => left -= size,
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "compile_cache/tests.rs"]
mod tests;
