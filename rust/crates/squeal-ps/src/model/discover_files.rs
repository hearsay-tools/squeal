//! `discover.ts`'s install and socket reads: a daemon script's harness, version and plugins, and
//! the runtime directory's sockets.

use super::*;

pub(super) struct Install {
    pub(super) version: Option<String>,
    pub(super) harness: Option<String>,
    pub(super) plugins: Option<String>,
    pub(super) marketplace: Option<String>,
}

pub(super) fn group(caps: &fancy_regex::Captures<'_, str>, i: usize) -> Option<String> {
    caps.get(i).map(|m| m.as_str().to_owned())
}

/// `installOf`.
pub(super) fn install_of(script: &str) -> Install {
    let cache = pattern(r"^({DOT}*/\.(claude|codex)/plugins)/cache/([^/]+)/squeal/([^/]+)/");
    if let Ok(Some(caps)) = cache.captures(script) {
        return Install {
            plugins: group(&caps, 1),
            harness: group(&caps, 2),
            marketplace: group(&caps, 3),
            version: group(&caps, 4),
        };
    }
    if let Ok(Some(caps)) = antigravity().captures(script) {
        return Install {
            harness: Some("antigravity".to_owned()),
            version: group(&caps, 2),
            plugins: None,
            marketplace: None,
        };
    }
    let package = pattern(r"/squeal-(pi|opencode)/dist/cli/squeal\.mjs$");
    Install {
        harness: package
            .captures(script)
            .ok()
            .flatten()
            .and_then(|c| group(&c, 1)),
        version: None,
        plugins: None,
        marketplace: None,
    }
}

/// `ANTIGRAVITY_INSTALL`.
pub(super) fn antigravity() -> fancy_regex::Regex {
    pattern(
        r"^({DOT}*/\.gemini)/(?:config/plugins/squeal|antigravity-cli/plugin_data/squeal/versions/([^/]+))/dist/",
    )
}

/// `antigravityInstalled`: the installed Antigravity plugin's `plugin.json` for a script under
/// `<.gemini>/`, and the version it names; `None` for any other script.
pub fn antigravity_installed(script: &str) -> Option<(String, Option<squeal_json::JsString>)> {
    let caps = antigravity().captures(script).ok().flatten()?;
    let gemini = caps.get(1)?.as_str();
    let manifest = join(&[gemini, "config", "plugins", "squeal", "plugin.json"]);
    let version = fs::read(&manifest)
        .ok()
        .and_then(|b| squeal_json::parse(&String::from_utf8_lossy(&b)).ok())
        .and_then(|v| v.get("version").and_then(|v| v.as_js_str().cloned()))
        .filter(|v| !v.is_empty());
    Some((manifest, version))
}

/// `/^squeal-([0-9a-f]{16})\.sock$/`.
pub(super) fn socket_worktree_id(name: &str) -> Option<&str> {
    name.strip_prefix("squeal-")
        .and_then(|rest| rest.strip_suffix(".sock"))
        .filter(|id| is_id(id))
}

/// `statSync(path)`'s `ino` and `mtimeMs`.
pub(super) fn stat_of(path: &str) -> Option<(f64, f64)> {
    use std::os::unix::fs::MetadataExt;
    let meta = fs::metadata(path).ok()?;
    Some((
        meta.ino() as f64,
        squeal_keys::js::stat_ms(meta.mtime(), meta.mtime_nsec()),
    ))
}

/// Legacy sockets live directly under XDG_RUNTIME_DIR, native ones in its `squeal`
/// subdirectory. Both can fall back to `/tmp/squeal-<uid>`.
pub(super) fn socket_files(
    source: &dyn PsSource,
    places: &PsPlaces,
    daemons: &[FoundDaemon],
) -> Vec<SocketFile> {
    let listeners = source.unix_listeners();
    let mut dirs: Vec<String> = Vec::new();
    let native = places
        .runtime_dir
        .as_deref()
        .map(|dir| join(&[dir, "squeal"]));
    for dir in [places.runtime_dir.clone(), Some(user_dir(places)), native]
        .into_iter()
        .flatten()
    {
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    let mut sockets = Vec::new();
    for dir in dirs {
        for name in names(&dir) {
            let Some(worktree_id) = socket_worktree_id(&name) else {
                continue;
            };
            let path = join(&[&dir, &name]);
            let Some((ino, mtime_ms)) = stat_of(&path) else {
                continue;
            };
            sockets.push(SocketFile {
                daemon_pid: holder_of(daemons, worktree_id),
                listening: listeners
                    .as_ref()
                    .map(|l| l.iter().any(|l| l.file_inode == ino)),
                worktree_id: worktree_id.to_owned(),
                mtime_ms,
                path,
            });
        }
    }
    sockets
}

/// A lock holder for this socket key, or a possible holder when locks cannot be read.
pub(super) fn holder_of(daemons: &[FoundDaemon], socket_id: &str) -> Option<f64> {
    daemons
        .iter()
        .find(|d| {
            d.clone_id
                .as_ref()
                .or(d.worktree_id.as_ref())
                .is_some_and(|id| id == socket_id)
                && d.holds_lock.unwrap_or(true)
        })
        .map(|d| d.row.pid)
}
