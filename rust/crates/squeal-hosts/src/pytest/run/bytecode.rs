//! Share only the unedited interpreter and venv between runs of one admission.
//! Worktree sources must never reuse a .pyc across same-size same-second edits.
use super::super::{environment::Environment, real, runtime::Scratch};
use std::{fs, io, os::unix::fs::symlink, path::Path};

pub(super) fn prepare(env: &Environment<'_>, dir: &Path, computed_plugins: bool) -> io::Result<()> {
    if env.bytecode.get().is_none() {
        // A concurrent first run can win this race. Drop the unused scratch.
        let _ = env.bytecode.set(Scratch::new(env.tree)?.into());
    }
    let cache = env.bytecode.get().unwrap();
    cache.check()?;
    let prefix = dir.join("bytecode");
    let root = real(env.tree.root());
    // An installed plugin can change in place without a new environment.
    // Never serve its old bytecode after a same-size, same-mtime edit.
    let mut links = Vec::new();
    if !computed_plugins {
        links.push(env.discovery.env.as_path());
    }
    links.extend(env.interpreter.real_path.ancestors().nth(2));
    links.retain(|p| !root.starts_with(real(p)) && !env.tree.root().starts_with(p));
    links.sort();
    let mut parent = None;
    for link in links {
        if parent.is_some_and(|p: &Path| link.starts_with(p)) {
            continue;
        }
        let relative = link.strip_prefix("/").map_err(io::Error::other)?;
        let shared = cache.0.join(relative);
        let local = prefix.join(relative);
        fs::create_dir_all(&shared)?;
        fs::create_dir_all(local.parent().unwrap())?;
        symlink(shared, local)?;
        parent = Some(link);
    }
    Ok(())
}
