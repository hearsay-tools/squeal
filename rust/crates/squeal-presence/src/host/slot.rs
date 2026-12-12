//! The slow group's slot directory as `slowSlotOf` names it (`slowSlotDirOf` in
//! `src/core/status/slot-holders.ts`): `slowSlotDir()` from `XDG_RUNTIME_DIR`, and under the user
//! config's `capacity.groupSlotScope` `"repository"` (the default) the repository's `repo.<key>`
//! in it (`slotFiles(...).dir`, `src/core/slow/slot-files.ts`).

use std::path::{Path, PathBuf};

use squeal_json::Value;
use squeal_keys::js::js_trim;

use crate::paths::node_join;

/// The environment the slot directory is named from, as Node's `process.env` holds it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HostEnv {
    pub xdg_runtime_dir: Option<String>,
    pub xdg_config_home: Option<String>,
    pub home: Option<String>,
}

impl HostEnv {
    /// Capture one caller's environment. Resolve an unset or empty HOME at the boundary,
    /// never from the process that later probes the slot.
    pub fn from_env(env: &dyn Fn(&str) -> Option<String>, home_dir: &dyn Fn() -> String) -> Self {
        let home = env("HOME")
            .filter(|h| !h.is_empty())
            .unwrap_or_else(home_dir);
        Self {
            xdg_runtime_dir: env("XDG_RUNTIME_DIR"),
            xdg_config_home: env("XDG_CONFIG_HOME"),
            home: Some(home),
        }
    }

    /// Process boundary for the standalone host-probe example.
    pub fn of_process() -> Self {
        let var = |name: &str| std::env::var_os(name).map(|v| v.to_string_lossy().into_owned());
        Self::from_env(&var, &crate::sys::home_dir)
    }
}

/// `capacity.groupSlotScope` (spec 019 D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupSlotScope {
    User,
    Repository,
}

/// A set value: non-empty and absolute (`isAbsolute`), as the XDG specification asks.
pub fn xdg_path(value: Option<&str>) -> Option<&str> {
    value.filter(|v| v.starts_with('/'))
}

/// `userConfigPath(env)`: `$XDG_CONFIG_HOME/squeal/config.json`, else under `$HOME/.config`, else
/// under the caller's supplied home fallback.
pub fn user_config_path(env: &HostEnv) -> PathBuf {
    let base = match xdg_path(env.xdg_config_home.as_deref()) {
        Some(xdg) => PathBuf::from(xdg),
        None => node_join(
            Path::new(env.home.as_deref().unwrap_or_default()),
            &[".config"],
        ),
    };
    node_join(&base, &["squeal", "config.json"])
}

/// `loadUserConfig({ env }).config.capacity.groupSlotScope`: the file's value when it is one of
/// the two, else the default `"repository"`, a file that is missing, unreadable, not JSON, not an
/// object, or whose `capacity` is not an object included.
pub fn group_slot_scope(env: &HostEnv) -> GroupSlotScope {
    let Ok(bytes) = std::fs::read(user_config_path(env)) else {
        return GroupSlotScope::Repository;
    };
    let Ok(config) = squeal_json::parse(&String::from_utf8_lossy(&bytes)) else {
        return GroupSlotScope::Repository;
    };
    match config.get("capacity").and_then(|c| c.get("groupSlotScope")) {
        Some(Value::String(s)) if *s == "user" => GroupSlotScope::User,
        _ => GroupSlotScope::Repository,
    }
}

/// The runtime pool, when the caller supplied an absolute runtime directory.
pub fn runtime_slot_dir(runtime: Option<&str>) -> Option<PathBuf> {
    xdg_path(runtime).map(|dir| node_join(Path::new(dir), &["squeal"]))
}

/// `slowSlotDir(env)`: `squeal` in `XDG_RUNTIME_DIR` when it is absolute, else `/tmp/squeal-<uid>`
/// (`userTmpDir`).
pub fn slow_slot_dir(env: &HostEnv, uid: u32) -> PathBuf {
    runtime_slot_dir(env.xdg_runtime_dir.as_deref())
        .unwrap_or_else(|| PathBuf::from(format!("/tmp/squeal-{uid}")))
}

/// Where the slow group's permits of the worktree whose common dir is `common_dir` are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotDir {
    /// The directory to read.
    At(PathBuf),
    /// The repository has no id yet. TypeScript's `repositoryId` would draw and write one, and
    /// the `repo.<key>` of a new id names no directory, so no permit is held. Read-only, Rust
    /// draws none (spec 032 D10).
    NoRepositoryId,
}

/// `slowSlotDirOf(store, worktreeId)`, the worktree's common dir given; `None` where it throws:
/// under scope `"repository"`, the worktree has no row (`common_dir` `None`) or `repositoryId`
/// would throw ([`repository_id`]).
pub fn slow_slot_dir_of(env: &HostEnv, uid: u32, common_dir: Option<&str>) -> Option<SlotDir> {
    let base = slow_slot_dir(env, uid);
    if group_slot_scope(env) == GroupSlotScope::User {
        return Some(SlotDir::At(base));
    }
    let id = match repository_id(Path::new(common_dir?)) {
        RepositoryId::Read(id) => id,
        RepositoryId::WouldDraw => return Some(SlotDir::NoRepositoryId),
        RepositoryId::Throws => return None,
    };
    // `createHash("sha256").update(id).digest("hex").slice(0, 16)`.
    let key = &squeal_keys::digest::sha256_hex(&[id.as_bytes()])[..16];
    Some(SlotDir::At(node_join(&base, &[&format!("repo.{key}")])))
}

/// What `repositoryId(commonDir)` (`src/core/daemon/scratch.ts`) gives, told without its writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepositoryId {
    /// The id it would return: the file's text, trimmed.
    Read(String),
    /// No id yet: it would draw and link a new one, which names no slot directory.
    WouldDraw,
    /// It would throw.
    Throws,
}

/// `repositoryId(commonDir)` without writing (spec 032 D10). It runs `mkdirSync(dir, {
/// recursive: true })`, writes a draft beside the id, links the draft to the id (`EEXIST`
/// ignored), unlinks the draft and reads the id, on every call, the id existing or not. Each
/// step that can throw, and how it is told here (`NOTES.md`, "Host probes: decisions"):
///
/// - `mkdirSync`: a component that is not a directory, or a missing one whose nearest existing
///   ancestor this process cannot write and search (`access(W_OK | X_OK)`), or a path that
///   cannot be stated: [`creatable_dir`].
/// - The draft's `writeFileSync`: `<commonDir>/squeal` exists and this process cannot write and
///   search it (`access`). A directory `mkdirSync` makes is this process's, so writable.
/// - `linkSync`: an existing id is `EEXIST`, ignored; any other refusal needs the directory's
///   write permission, checked above.
/// - `readFileSync`: the id exists (even a dangling link, which `linkSync` finds) and cannot be
///   read.
///
/// Not told without writing: a full disk or quota, a file system without hard links, a umask
/// without the owner's write bit for a directory `mkdirSync` makes, and races.
pub fn repository_id(common_dir: &Path) -> RepositoryId {
    let dir = node_join(common_dir, &["squeal"]);
    if !creatable_dir(&dir) {
        return RepositoryId::Throws;
    }
    if dir.exists() && !crate::sys::can_write_and_search(&dir) {
        return RepositoryId::Throws;
    }
    let file = node_join(&dir, &["repository-id"]);
    match std::fs::symlink_metadata(&file) {
        Ok(_) => {}
        // `linkSync` would put a new id in place.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return RepositoryId::WouldDraw,
        Err(_) => return RepositoryId::Throws,
    }
    match std::fs::read(&file) {
        Ok(bytes) => RepositoryId::Read(js_trim(&String::from_utf8_lossy(&bytes)).to_owned()),
        Err(_) => RepositoryId::Throws,
    }
}

/// `mkdirSync(dir, { recursive: true })` would not throw: `dir` is a directory (through links),
/// or it is missing and its parent is creatable, with the nearest existing ancestor a directory
/// this process can write and search. A dangling link is not missing: `mkdir` finds it
/// (`EEXIST`) and Node's stat of it then fails, so it throws (review wave-2c-r2 N3).
fn creatable_dir(dir: &Path) -> bool {
    match std::fs::metadata(dir) {
        Ok(stat) => stat.is_dir(),
        Err(e)
            if e.kind() == std::io::ErrorKind::NotFound
                && std::fs::symlink_metadata(dir).is_ok() =>
        {
            false
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => match dir.parent() {
            Some(parent) if parent.as_os_str().is_empty() => false,
            Some(parent) => {
                creatable_dir(parent)
                    && (!parent.exists() || crate::sys::can_write_and_search(parent))
            }
            None => false,
        },
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unusable_xdg_values_use_the_supplied_home_and_uid() {
        for value in [None, Some(""), Some("relative")] {
            for home in [None, Some(""), Some("/caller")] {
                let env = HostEnv::from_env(
                    &|key| match key {
                        "HOME" => home.map(str::to_owned),
                        "XDG_CONFIG_HOME" | "XDG_RUNTIME_DIR" => value.map(str::to_owned),
                        _ => None,
                    },
                    &|| "/fallback".to_owned(),
                );
                let expected = if home == Some("/caller") {
                    "/caller"
                } else {
                    "/fallback"
                };
                assert_eq!(
                    user_config_path(&env),
                    Path::new(expected).join(".config/squeal/config.json")
                );
                assert_eq!(slow_slot_dir(&env, 123), Path::new("/tmp/squeal-123"));
            }
        }
    }
}
