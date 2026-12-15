//! A user-specified program and arguments, never a shell string (026 D7.2).
pub(crate) mod process;
use squeal_worktree::WorktreeEnv;
use std::{collections::BTreeMap, ffi::OsString, process::Command, sync::atomic::AtomicBool};

pub struct HookRun<'a> {
    pub name: &'a str,
    pub argv: &'a [String],
    pub env: &'a WorktreeEnv,
    pub vars: &'a BTreeMap<OsString, OsString>,
    pub timeout_ms: u64,
    pub cancelled: Option<&'a AtomicBool>,
    /// Lifecycle hooks receive their context as variables and no input.
    pub stdin: &'a [u8],
}
pub fn run_hook(run: HookRun<'_>) -> Result<String, String> {
    let root = run.env.root();
    run_hook_in(run, root, process::AfterSpawn::Cancellable)
}
pub(super) fn run_hook_in(
    run: HookRun<'_>,
    cwd: &std::path::Path,
    after: process::AfterSpawn,
) -> Result<String, String> {
    let Some((program, args)) = run.argv.split_first() else {
        return Err(format!("the {} hook needs a program", run.name));
    };
    let what = format!("the {} hook ({program})", run.name);
    let mut cmd = Command::new(program);
    cmd.current_dir(cwd)
        .args(args)
        .env_clear()
        .envs(run.env.vars())
        .envs(run.vars)
        .env("PWD", cwd);
    let out = process::run_with(
        &mut cmd,
        run.stdin,
        run.timeout_ms,
        run.cancelled,
        16 * 1024 * 1024,
        after,
    )
    .map_err(|e| format!("{what} {e}"))?;
    if !out.status.success() {
        let how = out.status.code().map_or_else(
            || format!("was killed by {}", out.status),
            |code| format!("exited with code {code}"),
        );
        let context = if out.last().is_empty() {
            String::new()
        } else {
            format!(": {}", out.last())
        };
        return Err(format!("{what} {how}{context}"));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
