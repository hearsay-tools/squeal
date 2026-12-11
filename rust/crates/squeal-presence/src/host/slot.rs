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
    /// This process's environment; a value that is not UTF-8 is decoded as Node decodes it.
    pub fn of_process() -> Self {
        let var = |name| std::env::var_os(name).map(|v| v.to_string_lossy().into_owned());
        HostEnv {
            xdg_runtime_dir: var("XDG_RUNTIME_DIR"),
            xdg_config_home: var("XDG_CONFIG_HOME"),
            home: var("HOME"),
        }
    }
}

/// `capacity.groupSlotScope` (spec 019 D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupSlotScope {
    User,
    Repository,
}

/// A set value: non-empty and absolute (`isAbsolute`), as the XDG specification asks.
fn absolute(value: Option<&str>) -> Option<&str> {
    value.filter(|v| v.starts_with('/'))
}

/// `userConfigPath(env)`: `$XDG_CONFIG_HOME/squeal/config.json`, else under `$HOME/.config`, else
/// under `os.homedir()`'s.
pub fn user_config_path(env: &HostEnv) -> PathBuf {
    let base = match absolute(env.xdg_config_home.as_deref()) {
        Some(xdg) => PathBuf::from(xdg),
        None => {
            let home = match env.home.as_deref().filter(|h| !h.is_empty()) {
                Some(home) => PathBuf::from(home),
                None => std::env::home_dir().unwrap_or_default(),
            };
            node_join(&home, &[".config"])
        }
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

/// `slowSlotDir(env)`: `squeal` in `XDG_RUNTIME_DIR` when it is absolute, else `/tmp/squeal-<uid>`
/// (`userTmpDir`).
pub fn slow_slot_dir(env: &HostEnv, uid: u32) -> PathBuf {
    match absolute(env.xdg_runtime_dir.as_deref()) {
        Some(xdg) => node_join(Path::new(xdg), &["squeal"]),
        None => PathBuf::from(format!("/tmp/squeal-{uid}")),
    }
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
/// under scope `"repository"`, the worktree has no row (`common_dir` `None`) or its repository id
/// cannot be read for another reason than not existing.
pub fn slow_slot_dir_of(env: &HostEnv, uid: u32, common_dir: Option<&str>) -> Option<SlotDir> {
    let base = slow_slot_dir(env, uid);
    if group_slot_scope(env) == GroupSlotScope::User {
        return Some(SlotDir::At(base));
    }
    let id_file = node_join(Path::new(common_dir?), &["squeal", "repository-id"]);
    let text = match std::fs::read(&id_file) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        // `mkdirSync(.., { recursive: true })` makes a missing common dir too; a parent that is a
        // file (`ENOTDIR`) or an id that is a directory (`EISDIR`) throws there.
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Some(SlotDir::NoRepositoryId);
        }
        Err(_) => return None,
    };
    // `createHash("sha256").update(id).digest("hex").slice(0, 16)`.
    let key = &squeal_keys::digest::sha256_hex(&[js_trim(&text).as_bytes()])[..16];
    Some(SlotDir::At(node_join(&base, &[&format!("repo.{key}")])))
}
