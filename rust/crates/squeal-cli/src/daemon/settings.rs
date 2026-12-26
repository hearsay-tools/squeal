mod outer_run;
use squeal_daemon::socket::Settings;
use std::{
    collections::BTreeMap,
    env,
    ffi::{OsStr, OsString},
    io,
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
    let exe = squeal_presence::host::program()?;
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
    Ok(Settings {
        root: root.into(),
        home,
        git,
        node,
        bundle,
        env: validation_env(root)?,
    })
}

// Hook routing, launcher version selection and notice scope belong to the
// caller, not to the engine shared by every session in this worktree. Match
// exact names: other variables, even with these prefixes, can affect tests.
const LAUNCHER: &[&str] = &[
    "SQUEAL_HOOK_DEBUG",
    "SQUEAL_WAITER_TIMEOUT_MS",
    "SQUEAL_ADAPTER_ROOT",
    "PLUGIN_ROOT",
    "PLUGIN_DATA",
    "CLAUDE_PLUGIN_ROOT",
    "CLAUDE_PLUGIN_DATA",
    "CLAUDE_PROJECT_DIR",
    "CLAUDE_PID",
    "CLAUDECODE",
    "CLAUDE_ENV_FILE",
    "CLAUDE_CODE_SESSION_ID",
    "CLAUDE_CODE_SESSION_ATTENDED",
    "CLAUDE_CODE_ENTRYPOINT",
    "CODEX_SESSION_ID",
    "CODEX_THREAD_ID",
    "CODEX_MANAGED_BY_NPM",
    "CODEX_MANAGED_PACKAGE_ROOT",
    "ANTIGRAVITY_CONVERSATION_ID",
    "OPENCODE",
    "OPENCODE_PID",
    "OPENCODE_SESSION_ID",
    "OPENCODE_AGENT_ID",
    "PI_SESSION_ID",
];

fn validation_env(root: &Path) -> io::Result<BTreeMap<OsString, OsString>> {
    let mut vars: BTreeMap<_, _> = env::vars_os().collect();
    for key in ["_", "PWD", "OLDPWD", "SHLVL", "TMPDIR", "TEMP", "TMP"] {
        vars.remove(OsStr::new(key));
    }
    outer_run::leave(&mut vars);
    // A caller inside a test has the mark of that test's run, whose end ends
    // every process with it. The daemon's processes outlive that run (032-990).
    vars.remove(OsStr::new(squeal_wire::leftovers::VARIABLE));
    // Mirror src/core/env and the launcher preload. Unmarked settings are
    // the user's, including a user-supplied Node compile cache.
    for (marker, key) in [
        ("SQUEAL_OWN_COMPILE_CACHE", "NODE_COMPILE_CACHE"),
        ("SQUEAL_ARENA_CAP", "MALLOC_ARENA_MAX"),
    ] {
        if vars.get(OsStr::new(marker)).is_some_and(|v| v == "1") {
            vars.remove(OsStr::new(marker));
            vars.remove(OsStr::new(key));
        }
    }
    if let Some(value) = vars.remove(OsStr::new("SQUEAL_CARRIED_NODE_USE_ENV_PROXY")) {
        vars.insert("NODE_USE_ENV_PROXY".into(), value);
    }
    if LAUNCHER
        .iter()
        .any(|key| vars.contains_key(OsStr::new(key)))
    {
        // A project may explicitly key even a launcher variable. Keep those
        // values for both key construction and the daemon's conflict check.
        let policy = squeal_json::Value::Object(squeal_policy::load_bounded_policy(root)?.policy);
        let keyed = policy["env"]["allowlist"]
            .as_array()
            .ok_or(io::ErrorKind::InvalidData)?;
        for &key in LAUNCHER {
            if !keyed.iter().any(|v| v.as_str() == Some(key)) {
                vars.remove(OsStr::new(key));
            }
        }
    }
    Ok(vars)
}
