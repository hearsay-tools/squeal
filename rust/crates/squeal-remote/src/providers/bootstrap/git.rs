//! All local git processes use the registration's git executable and environment.
use super::check;
use crate::{provider::MachineResult, providers::hook::process};
use squeal_worktree::WorktreeEnv;
use std::{fs::File, io, process::Command, sync::atomic::AtomicBool};

pub(super) fn clean(cmd: &mut Command) {
    for key in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_OBJECT_DIRECTORY",
    ] {
        cmd.env_remove(key);
    }
    cmd.env("GIT_OPTIONAL_LOCKS", "0");
}
pub(super) fn command(env: &WorktreeEnv) -> MachineResult<Command> {
    let mut cmd = env.command(env.git())?;
    clean(&mut cmd);
    Ok(cmd)
}
pub(super) fn run(
    cmd: &mut Command,
    input: &[u8],
    ms: u64,
    cancel: Option<&AtomicBool>,
) -> MachineResult<String> {
    check(cancel)?;
    let result = process::run(cmd, input, ms, cancel, 256 * 1024 * 1024);
    let out = succeeded(result, cancel)?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
/// As `run`, but `file` gets what git prints.
pub(super) fn run_into(
    cmd: &mut Command,
    file: File,
    input: &[u8],
    ms: u64,
    cancel: Option<&AtomicBool>,
) -> MachineResult<()> {
    check(cancel)?;
    let result = process::run_into(cmd, file, input, ms, cancel);
    succeeded(result, cancel).map(drop)
}
fn succeeded(
    result: io::Result<process::Output>,
    cancel: Option<&AtomicBool>,
) -> MachineResult<process::Output> {
    check(cancel)?;
    let out = result?;
    if !out.status.success() {
        return Err(format!("git {}: {}", out.status, out.last()).into());
    }
    Ok(out)
}
pub(super) fn text(
    env: &WorktreeEnv,
    args: &[&str],
    cancel: Option<&AtomicBool>,
) -> MachineResult<String> {
    run(command(env)?.args(args), &[], 30_000, cancel)
}
