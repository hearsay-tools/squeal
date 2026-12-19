//! Checkout git commands and the installer share the proof's deadline. A process
//! group owns their children too. Capture git bytes without a blocked pipe reader.
use super::Stop;
use crate::code_gate::{bounded_exit, deadline, runner::Vars};
use squeal_remote::tree_install::{LOCKFILES, install_command};
use std::{
    fs,
    io::{Read, Seek},
    path::Path,
    process::{Command, Stdio},
    time::Instant,
};

pub(super) fn git(root: &Path, end: Instant, args: &[&str]) -> Result<String, Stop> {
    let mut out = tempfile::tempfile()?;
    let mut cmd = Command::new("git");
    cmd.current_dir(root)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(Stdio::null())
        .stdout(out.try_clone()?);
    for key in GIT_ENV {
        cmd.env_remove(key);
    }
    if bounded_exit(&mut cmd, end)? != Some(0) {
        return Err(format!("git {} failed", args[0]).into());
    }
    out.rewind()?;
    let mut text = String::new();
    out.read_to_string(&mut text)?;
    Ok(text)
}
pub(super) const GIT_ENV: [&str; 5] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_OBJECT_DIRECTORY",
];
pub(super) fn names(root: &Path, end: Instant, args: &[&str]) -> Result<Vec<String>, Stop> {
    Ok(git(root, end, args)?
        .split_terminator('\0')
        .map(str::to_owned)
        .collect())
}

pub(super) fn install(tree: &Path, vars: &Vars, end: Instant) -> Result<(), Stop> {
    Stop::left(end)?;
    let path = tree.join("package.json");
    if !path.try_exists()? && !LOCKFILES.iter().any(|name| tree.join(name).exists()) {
        return Ok(());
    }
    let manifest = fs::read_to_string(path)
        .ok()
        .and_then(|s| squeal_json::parse(&s).ok())
        .unwrap_or(squeal_json::Value::Null);
    let line = install_command(tree, &manifest)?;
    let mut words = line.split_ascii_whitespace();
    let mut cmd = Command::new(words.next().ok_or("empty install command")?);
    cmd.env_clear()
        .envs(vars)
        .args(words)
        .current_dir(tree)
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    let until = end.min(deadline(300));
    match bounded_exit(&mut cmd, until) {
        Ok(Some(0)) => Ok(()),
        Ok(Some(code)) => Err(format!("{line}: exit {code}").into()),
        Ok(None) => Err(format!("{line}: terminated").into()),
        Err(Stop::Budget) if until < end => Err(format!("{line}: timed out after 300 s").into()),
        Err(e) => Err(e),
    }
}
