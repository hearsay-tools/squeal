use squeal_daemon::socket::Settings;
use std::{
    env, io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

fn executable(name: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|path| {
            path.metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
}

fn bundle() -> io::Result<PathBuf> {
    if let Some(path) = env::var_os("SQUEAL_RUNNER_HOST").filter(|p| !p.is_empty()) {
        return env::current_dir().map(|cwd| cwd.join(path));
    }
    let exe = env::current_exe()?;
    let dir = exe.parent().ok_or(io::ErrorKind::NotFound)?;
    let name = "dist/cli/runner-host.mjs";
    let sibling = dir.join(name);
    // Resolve only against the trusted installation, never a project cwd.
    let parent = dir.parent().unwrap_or(dir);
    for path in [
        sibling.clone(),
        parent.join(name),
        dir.join("plugins/claude-code/dist/cli/squeal.mjs"),
        parent.join("plugins/claude-code/dist/cli/squeal.mjs"),
    ] {
        if path.is_file() {
            return Ok(path);
        }
    }
    // In a Cargo checkout the committed bundle sits above rust/target/<profile>.
    if parent.ends_with("rust/target")
        && let Some(base) = parent.ancestors().nth(2)
    {
        return Ok(base.join("plugins/claude-code/dist/cli/squeal.mjs"));
    }
    Ok(sibling)
}

pub(crate) fn settings(root: &Path) -> io::Result<Settings> {
    let git = executable("git").ok_or_else(|| io::Error::other("git not on PATH"))?;
    let bundle = bundle()?;
    // The engine resolves project pins against this caller's Node, not the
    // detached daemon's PATH. Native-only worktrees need neither Node nor JS.
    let node = executable("node")
        .filter(|_| bundle.is_file())
        .unwrap_or_default();
    let home = squeal_presence::host::home_dir().into();
    let env = env::vars_os()
        .filter(|(k, _)| {
            !matches!(
                k.to_str(),
                Some(
                    "_" | "PWD"
                        | "OLDPWD"
                        | "SHLVL"
                        | "TMPDIR"
                        | "TEMP"
                        | "TMP"
                        | "SQUEAL_HOOK_DEBUG"
                        | "SQUEAL_WAITER_TIMEOUT_MS"
                        | "CLAUDE_PROJECT_DIR"
                        | "CLAUDE_CODE_SESSION_ATTENDED"
                        | "CLAUDE_CODE_ENTRYPOINT"
                        | "CODEX_SESSION_ID"
                        | "ANTIGRAVITY_CONVERSATION_ID"
                )
            )
        })
        .collect();
    Ok(Settings {
        root: root.into(),
        home,
        git,
        node,
        bundle,
        env,
    })
}
