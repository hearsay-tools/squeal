//! Where Codex and the fixed plugin keep things, and plain release versions.

use std::fs;
use std::path::{Component, Path, PathBuf};

use super::{MARKETPLACE_NAME, PLUGIN_NAME};

/// `io.env` with an empty value read as unset.
pub(super) fn set(io: &crate::Io<'_>, name: &str) -> Option<String> {
    (io.env)(name).filter(|v| !v.is_empty())
}

/// `launcher.ts`'s Codex home: `CODEX_HOME`, else `join(HOME ?? "", ".codex")`, unresolved.
pub(super) fn launcher_codex_home(io: &crate::Io<'_>) -> PathBuf {
    match set(io, "CODEX_HOME") {
        Some(home) => PathBuf::from(home),
        None => PathBuf::from((io.env)("HOME").unwrap_or_default()).join(".codex"),
    }
}

/// `runtime.ts`'s Codex home: `resolve(CODEX_HOME || join(HOME || homedir(), ".codex"))`.
pub(super) fn runtime_codex_home(io: &crate::Io<'_>) -> PathBuf {
    let home = match set(io, "CODEX_HOME") {
        Some(home) => PathBuf::from(home),
        None => PathBuf::from(set(io, "HOME").unwrap_or_else(squeal_presence::host::home_dir))
            .join(".codex"),
    };
    resolve(&io.cwd, &home)
}

/// Node's `path.resolve(cwd, path)`: absolute and lexically normalized.
pub(super) fn resolve(cwd: &Path, path: &Path) -> PathBuf {
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    };
    let mut out = PathBuf::from("/");
    for part in joined.components() {
        match part {
            Component::Normal(name) => out.push(name),
            Component::ParentDir => {
                out.pop();
            }
            Component::RootDir | Component::CurDir | Component::Prefix(_) => {}
        }
    }
    out
}

/// `launcher.ts`'s `codexPluginData`: `PLUGIN_DATA` when set, else Codex's data directory for
/// `squeal@hearsay`.
pub(super) fn launcher_plugin_data(io: &crate::Io<'_>) -> PathBuf {
    set(io, "PLUGIN_DATA").map_or_else(
        || {
            launcher_codex_home(io)
                .join("plugins")
                .join("data")
                .join(format!("squeal-{MARKETPLACE_NAME}"))
        },
        PathBuf::from,
    )
}

/// `runtime.ts`'s `codexRuntimeData`: an absolute `PLUGIN_DATA`, else Codex's data directory.
pub(super) fn runtime_data(io: &crate::Io<'_>) -> PathBuf {
    if let Some(data) = set(io, "PLUGIN_DATA").filter(|d| Path::new(d).is_absolute()) {
        return PathBuf::from(data);
    }
    runtime_codex_home(io)
        .join("plugins")
        .join("data")
        .join(format!("{PLUGIN_NAME}-{MARKETPLACE_NAME}"))
}

/// `<plugins>/cache/hearsay/squeal`.
pub(super) fn cache_dir(codex_home: &Path) -> PathBuf {
    codex_home
        .join("plugins")
        .join("cache")
        .join(MARKETPLACE_NAME)
        .join(PLUGIN_NAME)
}

/// The newest plain-version entry of `dir` that `accept` takes; `None` without one.
pub(super) fn newest(dir: &Path, accept: impl Fn(&Path) -> bool) -> Option<String> {
    let mut best: Option<String> = None;
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if parts(&name).is_none() || !accept(&dir.join(&name)) {
            continue;
        }
        if best.as_deref().is_none_or(|b| is_newer(&name, b)) {
            best = Some(name);
        }
    }
    best
}

/// `^\d+\.\d+\.\d+$` as three numbers, `Number` of each part.
fn parts(version: &str) -> Option<[f64; 3]> {
    let mut out = [0.0; 3];
    let mut split = version.split('.');
    for slot in &mut out {
        let part = split.next()?;
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *slot = part.parse().ok()?;
    }
    split.next().is_none().then_some(out)
}

/// A plain release `^\d+\.\d+\.\d+$`.
pub(super) fn is_version(version: &str) -> bool {
    parts(version).is_some()
}

/// True when `version` is a plain release strictly newer than `than`.
pub(super) fn is_newer(version: &str, than: &str) -> bool {
    let (Some(a), Some(b)) = (parts(version), parts(than)) else {
        return false;
    };
    for (x, y) in a.iter().zip(b) {
        if *x != y {
            return *x > y;
        }
    }
    false
}

/// Whether `root` is the fixed plugin's adapter: `hooks/hooks.json` and the directory `seed/`.
pub(super) fn is_adapter_root(root: &Path) -> bool {
    fs::metadata(root.join("hooks").join("hooks.json")).is_ok_and(|m| m.is_file())
        && fs::metadata(root.join("seed")).is_ok_and(|m| m.is_dir())
}

/// `launcher.ts`'s `isFixedPlugin`: its manifest, `hooks/hooks.json` and `seed`, of any type.
pub(super) fn is_fixed_plugin(dir: &Path) -> bool {
    [
        dir.join(".codex-plugin").join("plugin.json"),
        dir.join("hooks").join("hooks.json"),
        dir.join("seed"),
    ]
    .iter()
    .all(|p| p.exists())
}

/// A path as text for output; Squeal's paths are UTF-8.
pub(super) fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::{is_newer, is_version, resolve};
    use std::path::Path;

    #[test]
    fn versions_compare_by_number() {
        assert!(is_newer("0.1.10", "0.1.9"));
        assert!(!is_newer("0.1.9", "0.1.9"));
        assert!(!is_newer("0.2.0-beta", "0.1.0"));
        assert!(is_version("10.0.0") && !is_version("1.0") && !is_version("1.0.0.0"));
    }

    #[test]
    fn resolve_is_lexical() {
        assert_eq!(
            resolve(Path::new("/a/b"), Path::new("../c/./d")),
            Path::new("/a/c/d")
        );
        assert_eq!(
            resolve(Path::new("/a"), Path::new("/x/../y")),
            Path::new("/y")
        );
    }
}
