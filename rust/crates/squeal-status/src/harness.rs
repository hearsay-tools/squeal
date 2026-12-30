//! How status text names the CLI (`statusCommand`, `src/cli/status-command.ts`) and the line
//! text `status` ends with in a harness shell whose session no consumer registered
//! (`codexStatusLine`, `piStatusLine`, `opencodeStatusLine`, `antigravityStatusLine` in
//! `src/cli/<harness>/status.ts`).
//!
//! Where TypeScript names its own bundle (`node --disable-warning=ExperimentalWarning
//! <bundle>`, or Pi's and OpenCode's Node and bundle), this binary names itself, shell-quoted:
//! Codex and Antigravity prefer a launcher in plugin data, then in the plugin root.

use std::path::{Path, PathBuf};

use squeal_json::{JsString, Value};
use squeal_store::layout::{StorePaths, find_worktree_root, resolve_common_dir, worktree_id_for};
use squeal_store::repos::consumers;
use squeal_store::{BUSY_TIMEOUT, ReadOptions, StoreError, StoreKind};
use squeal_text::posix::normalize;
use squeal_text::words::shell_word;

use crate::timing;

/// One environment variable, `None` when unset.
pub type Env<'a> = &'a dyn Fn(&str) -> Option<String>;

/// `INSTALL_SH_COMMAND`.
pub const INSTALL_SH_COMMAND: &str =
    "curl -fsSL https://github.com/hearsay-tools/squeal/releases/latest/download/install.sh | sh";

/// `CODEX_TRUST_STEP`, with `PLUGIN_ID` (`squeal@hearsay`).
const CODEX_TRUST_STEP: &str =
    "open the Codex TUI, run /hooks and trust the hooks of squeal@hearsay";

/// `ANTIGRAVITY_DISABLED`.
const ANTIGRAVITY_DISABLED: &str = "the Squeal plugin is disabled in ~/.gemini/config/config.json (agy plugin enable squeal enables it)";

fn set(env: Env<'_>, name: &str) -> Option<String> {
    env(name).filter(|v| !v.is_empty())
}

fn word(path: &str) -> String {
    shell_word(&JsString::from(path))
        .to_string_lossy()
        .into_owned()
}

/// `statusCommand(env, cli)`, `exe` being this binary.
pub fn status_command(env: Env<'_>, exe: &Path) -> JsString {
    resolve_command(env, exe, &|path| path.is_file())
}

fn resolve_command(env: Env<'_>, exe: &Path, installed: &dyn Fn(&Path) -> bool) -> JsString {
    for key in [
        "CODEX_SESSION_ID",
        "PI_SESSION_ID",
        "OPENCODE_SESSION_ID",
        "ANTIGRAVITY_CONVERSATION_ID",
    ] {
        if set(env, key).is_none() {
            continue;
        }
        // Pi and OpenCode relaunch their own CLI, not an outer shell's plugin.
        if matches!(key, "CODEX_SESSION_ID" | "ANTIGRAVITY_CONVERSATION_ID") {
            return plugin_command(env, exe, installed);
        }
        return word(&exe.to_string_lossy()).into();
    }
    "squeal".into()
}

/// A Codex hook names its launcher even when it receives no CODEX_SESSION_ID.
pub fn codex_command(env: Env<'_>, exe: &Path) -> JsString {
    plugin_command(env, exe, &|path| path.is_file())
}

fn plugin_command(env: Env<'_>, exe: &Path, installed: &dyn Fn(&Path) -> bool) -> JsString {
    for variable in ["PLUGIN_DATA", "PLUGIN_ROOT"] {
        if let Some(dir) = set(env, variable) {
            let launcher = join(&dir, "bin/squeal");
            if installed(Path::new(&launcher)) {
                return word(&launcher).into();
            }
            if variable == "PLUGIN_ROOT" {
                return format!(
                    "node --disable-warning=ExperimentalWarning {}",
                    word(&join(&dir, "dist/cli/squeal.mjs"))
                )
                .into();
            }
        }
    }
    word(&exe.to_string_lossy()).into()
}

/// The first harness line that applies: Codex's, Pi's, OpenCode's, then Antigravity's.
pub fn harness_line(cwd: &Path, env: Env<'_>, exe: &Path) -> Option<String> {
    codex_line(cwd, env)
        .or_else(|| pi_line(cwd, env, exe))
        .or_else(|| opencode_line(cwd, env))
        .or_else(|| antigravity_line(cwd, env))
}

/// Whether the line is said: no consumer of `session` here, or no store (`no-store`, outside a
/// worktree included). A store that cannot answer otherwise says nothing.
fn unregistered(cwd: &Path, session: &str) -> bool {
    let Some(root) = find_worktree_root(cwd) else {
        return true;
    };
    let Ok(Some(common)) = resolve_common_dir(&root) else {
        return true;
    };
    let Ok(id) = worktree_id_for(&root) else {
        return false;
    };
    let options = ReadOptions {
        retry: BUSY_TIMEOUT,
        busy_timeout: BUSY_TIMEOUT,
    };
    let path = StorePaths::of(&common).store;
    let read = timing::read_with(&path, StoreKind::Main, options, |s| {
        Ok(consumers(s, &id)?
            .iter()
            .any(|c| c.consumer.session_id == session))
    });
    match read {
        Ok(registered) => !registered,
        Err(StoreError::Missing { .. }) => true,
        Err(_) => false,
    }
}

fn codex_line(cwd: &Path, env: Env<'_>) -> Option<String> {
    let session = set(env, "CODEX_SESSION_ID")?;
    unregistered(cwd, &session).then(|| {
        format!(
            "Codex: no Squeal consumer is registered for this session in this worktree (CODEX_SESSION_ID {session}). \
             Either Squeal's hooks do not run in it, or none has registered it yet: hooks that ran before \
             the store existed register nothing, and the next prompt or tool result does. \
             If the hooks do not run and the plugin is installed, {CODEX_TRUST_STEP}; \
             without the plugin, run squeal init --harness codex.\n"
        )
    })
}

fn pi_line(cwd: &Path, env: Env<'_>, exe: &Path) -> Option<String> {
    let session = set(env, "PI_SESSION_ID")?;
    unregistered(cwd, &session).then(|| {
        format!(
            "Pi: no Squeal consumer is registered for this session in this worktree (PI_SESSION_ID {session}). \
             Either the Squeal Pi extension is not loaded in it, or it has not registered the session yet: \
             a session that started before the store existed registers at its next tool call. \
             Without the extension, install it with {}, then start Pi again.\n",
            pi_install_command(exe)
        )
    })
}

/// `piInstallCommand(cli)`: `pi install` of the package three directories up when its manifest
/// names `squeal-pi`, else `install.sh`.
fn pi_install_command(exe: &Path) -> String {
    let root = exe.parent().and_then(Path::parent).and_then(Path::parent);
    let Some(root) = root else {
        return INSTALL_SH_COMMAND.to_owned();
    };
    let named = read_json(&root.join("package.json"))
        .and_then(|m| m.get("name").and_then(Value::as_str).map(str::to_owned));
    if named.as_deref() == Some("squeal-pi") {
        return format!("pi install {}", word(&root.to_string_lossy()));
    }
    INSTALL_SH_COMMAND.to_owned()
}

fn opencode_line(cwd: &Path, env: Env<'_>) -> Option<String> {
    let session = set(env, "OPENCODE_SESSION_ID");
    if session.is_none() && env("OPENCODE").as_deref() != Some("1") {
        return None;
    }
    if !uses_squeal_at(cwd) {
        return Some(
            "OpenCode: this repository is not set up for Squeal (no squeal.config.json and no Squeal store), \
             so the Squeal OpenCode plugin stays off in it. Run squeal setup, then start OpenCode again.\n"
                .to_owned(),
        );
    }
    let Some(session) = session else {
        return Some(format!(
            "OpenCode: this shell runs under OpenCode (OPENCODE=1) without OPENCODE_SESSION_ID, \
             so the Squeal OpenCode plugin did not run in this session. \
             Install it with {INSTALL_SH_COMMAND}, then start OpenCode again.\n"
        ));
    };
    unregistered(cwd, &session).then(|| {
        format!(
            "OpenCode: no Squeal consumer is registered for this session in this worktree (OPENCODE_SESSION_ID {session}). \
             The Squeal OpenCode plugin ran in it but has not registered the session here yet: \
             it registers at the session's next message, also when it started before the store existed, \
             and a session may be registered in another worktree of the repository. \
             If the plugin is not installed, install it with {INSTALL_SH_COMMAND}, then start OpenCode again.\n"
        )
    })
}

fn antigravity_line(cwd: &Path, env: Env<'_>) -> Option<String> {
    let conversation = set(env, "ANTIGRAVITY_CONVERSATION_ID")?;
    if !unregistered(cwd, &conversation) {
        return None;
    }
    let install = format!("{INSTALL_SH_COMMAND} -s -- --antigravity");
    let cause = match antigravity_plugin(env) {
        None => format!(
            " No Squeal plugin is in ~/.gemini/config/plugins/squeal: install it with {install}, then start Antigravity again."
        ),
        Some(true) => {
            format!(" Its hooks do not run: {ANTIGRAVITY_DISABLED}; to reinstall, run {install}.")
        }
        Some(false) => format!(
            " If the hooks do not run, reinstall the plugin with {install}, then start Antigravity again."
        ),
    };
    Some(format!(
        "Antigravity: no Squeal consumer is registered for this conversation in this worktree (ANTIGRAVITY_CONVERSATION_ID {conversation}). \
         Either Squeal's hooks do not run in it, or none has registered it yet: hooks that ran before \
         the store existed register nothing, and the next prompt does.{cause}\n"
    ))
}

/// `antigravityPlugin(env)`: whether the installed plugin is disabled; `None` without a manifest
/// naming a version.
fn antigravity_plugin(env: Env<'_>) -> Option<bool> {
    let home = env("HOME").unwrap_or_default();
    let dir = join(&home, ".gemini/config/plugins/squeal");
    let manifest = read_json(Path::new(&join(&dir, "plugin.json")))?;
    // `typeof version === "string"`: any JavaScript string, lone surrogates included
    // (review wave-3c B2).
    let version = manifest.get("version").and_then(Value::as_js_str)?;
    if version.is_empty() {
        return None;
    }
    let config = read_json(Path::new(&join(&home, ".gemini/config/config.json")));
    let entry = config
        .as_ref()
        .and_then(|c| c.get("plugins"))
        .filter(|p| p.as_object().is_some())
        .and_then(|p| p.get("squeal"))
        .filter(|e| e.as_object().is_some());
    Some(
        match entry
            .and_then(|e| e.get("enabled"))
            .and_then(Value::as_bool)
        {
            Some(enabled) => !enabled,
            None => manifest.get("disabled").and_then(Value::as_bool) == Some(true),
        },
    )
}

/// `readJson(path)`: the file's JSON when it is an object (not an array), else `None`.
fn read_json(path: &Path) -> Option<Value> {
    let text = std::fs::read(path).ok()?;
    let value = squeal_json::parse(&String::from_utf8_lossy(&text)).ok()?;
    value.as_object().is_some().then_some(value)
}

/// `usesSquealAt(dir)` (`src/harness/opencode/host.ts`): a `squeal.config.json` in `dir` or at
/// the worktree root above it, or a Squeal store in the repository's common git dir.
pub fn uses_squeal_at(dir: &Path) -> bool {
    if dir.as_os_str().is_empty() {
        return false;
    }
    let is_file = |p: &Path| std::fs::metadata(p).is_ok_and(|m| m.is_file());
    if is_file(&dir.join("squeal.config.json")) {
        return true;
    }
    let mut root = dir.to_path_buf();
    while !root.join(".git").exists() {
        match root.parent() {
            Some(up) => root = up.to_path_buf(),
            None => return false,
        }
    }
    if is_file(&root.join("squeal.config.json")) {
        return true;
    }
    let mut git = root.join(".git");
    if is_file(&git) {
        let Some(named) = first_line(&git) else {
            return false;
        };
        let named = named
            .strip_prefix("gitdir:")
            .unwrap_or(&named)
            .trim()
            .to_owned();
        git = absolute_in(&root, &named);
        if is_file(&git.join("commondir")) {
            let Some(common) = first_line(&git.join("commondir")) else {
                return false;
            };
            let common = common.trim();
            if !common.is_empty() {
                git = absolute_in(&git, common);
            }
        }
    }
    git.join("squeal").exists()
}

fn first_line(path: &Path) -> Option<String> {
    let text = std::fs::read(path).ok()?;
    let text = String::from_utf8_lossy(&text);
    Some(text.split('\n').next().unwrap_or("").to_owned())
}

fn absolute_in(base: &Path, path: &str) -> PathBuf {
    if path.starts_with('/') {
        PathBuf::from(path)
    } else {
        PathBuf::from(join(&base.to_string_lossy(), path))
    }
}

/// Node's `path.posix.join(a, b)`: joined with `/`, then [`normalize`]d.
pub fn join(a: &str, b: &str) -> String {
    let joined = match (a.is_empty(), b.is_empty()) {
        (true, true) => return ".".to_owned(),
        (true, false) => b.to_owned(),
        (false, true) => a.to_owned(),
        (false, false) => format!("{a}/{b}"),
    };
    normalize(&joined)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_prefer_installed_launchers_only_in_plugin_shells() {
        let exe = Path::new("/native cli/squeal");
        for session in [
            "CODEX_SESSION_ID",
            "ANTIGRAVITY_CONVERSATION_ID",
            "PI_SESSION_ID",
            "OPENCODE_SESSION_ID",
        ] {
            let env = |name: &str| match name {
                "PLUGIN_DATA" => Some("/data here".into()),
                "PLUGIN_ROOT" => Some("/plugin here".into()),
                key if key == session => Some("session".into()),
                _ => None,
            };
            let own = "'/native cli/squeal'";
            assert_eq!(
                status_command(&|k| (k == session).then(|| "x".into()), exe),
                own
            );
            let command = |present: &dyn Fn(&Path) -> bool| resolve_command(&env, exe, present);
            if matches!(session, "PI_SESSION_ID" | "OPENCODE_SESSION_ID") {
                assert_eq!(command(&|_| true), own);
                continue;
            }
            assert_eq!(command(&|_| true), "'/data here/bin/squeal'");
            assert_eq!(
                command(&|p| p.starts_with("/plugin here")),
                "'/plugin here/bin/squeal'"
            );
            assert_eq!(
                command(&|_| false),
                "node --disable-warning=ExperimentalWarning '/plugin here/dist/cli/squeal.mjs'"
            );
        }
        assert_eq!(status_command(&|_| None, exe), "squeal");
    }

    #[test]
    fn joins_as_node_path_posix() {
        assert_eq!(join("/p/", "dist/cli/squeal.mjs"), "/p/dist/cli/squeal.mjs");
        assert_eq!(join("/p/x/..", "bin/squeal"), "/p/bin/squeal");
        assert_eq!(join("", ".gemini"), ".gemini");
        assert_eq!(join("", ""), ".");
        assert_eq!(join("a/", ""), "a/");
    }
}
