//! The first copy to a machine: a history that this repository already packed,
//! and a small bundle with what came after it (032-1216).
use super::{
    GitState,
    bundle_cache::{Cache, pack, private_bundle, repository},
    check, full_bundle_key, git,
};
use crate::provider::MachineResult;
use squeal_worktree::WorktreeEnv;
use std::{
    collections::HashSet,
    fs::{self, File},
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};
/// A base this far behind costs each copy more than a new one costs once.
const STALE_BYTES: u64 = 16 * 1024 * 1024;

/// What brings a machine from the history it was sent first to the local one.
pub struct Since {
    /// What the second bundle builds on. The machine never shows these refs.
    pub refs: String,
    /// None: only the refs differ.
    pub bundle: Option<PathBuf>,
}
pub struct FirstCopy {
    /// Open at its start, and read once: each copy opens its own.
    pub full: File,
    /// None: `full` is of the local HEAD and tags.
    pub since: Option<Since>,
}
pub fn first_copy(
    env: &WorktreeEnv,
    local: &GitState,
    dir: &Path,
    ms: u64,
    cancel: Option<&AtomicBool>,
) -> MachineResult<FirstCopy> {
    check(cancel)?;
    let copy = cached(env, local, dir, ms, cancel).or_else(|_| {
        let full = private_bundle(env, dir, ms, cancel)?;
        MachineResult::Ok(FirstCopy { full, since: None })
    })?;
    check(cancel)?;
    Ok(copy)
}
fn cached(
    env: &WorktreeEnv,
    local: &GitState,
    dir: &Path,
    ms: u64,
    cancel: Option<&AtomicBool>,
) -> MachineResult<FirstCopy> {
    let cache = Cache::open(env, local, ms, cancel)?;
    let mut refused = Vec::new();
    loop {
        let (held, full) = cache.fill(Some(&refused))?;
        if full_bundle_key(&held) == full_bundle_key(local) {
            return Ok(FirstCopy { full, since: None });
        }
        if let Ok(since) = since(&cache, &held, &full, dir) {
            let since = Some(since);
            return Ok(FirstCopy { full, since });
        }
        check(cancel)?;
        refused.push(held.refs);
    }
}
/// The base's HEAD and its tags that are also names here, and what the machine
/// then lacks. An error means that the base is not usable.
fn since(cache: &Cache<'_>, base: &GitState, full: &File, dir: &Path) -> MachineResult<Since> {
    let names = tags(&cache.local.refs).map(|t| t.1).collect::<HashSet<_>>();
    let kept = tags(&base.refs).filter(|(_, name)| names.contains(name));
    let (mut refs, mut not) = (format!("head {}", base.head), format!("^{}\n", base.head));
    for (id, name) in kept {
        refs.push_str(&format!("\ntag {id} {name}"));
        not.push_str(&format!("^{id}\n"));
    }
    let path = dir.join("since.bundle");
    let args = ["--ignore-missing", "HEAD", "--tags", "--stdin"];
    let bundle = match pack(cache.env, &path, &args, &not, cache.ms, cache.cancel) {
        Ok(()) => {
            let len = fs::metadata(&path)?.len();
            if len > STALE_BYTES && len > full.metadata()?.len() / 2 {
                return Err("the base is far behind".into());
            }
            Some(path)
        }
        // Git refuses an empty bundle: then only the refs differ.
        Err(e) => {
            let mut cmd = git::command(cache.env)?;
            cmd.args(["rev-list", "-n1", "--objects"]).args(args);
            let more = git::run(&mut cmd, not.as_bytes(), cache.ms, cache.cancel)?;
            if !more.is_empty() {
                return Err(e);
            }
            None
        }
    };
    if !repository(cache.env, cache.cancel)?.1 {
        return Err("the history was cut while packing".into());
    }
    Ok(Since { refs, bundle })
}
fn tags(refs: &str) -> impl Iterator<Item = (&str, &str)> {
    refs.lines()
        .filter_map(|l| l.strip_prefix("tag ")?.split_once(' '))
}
