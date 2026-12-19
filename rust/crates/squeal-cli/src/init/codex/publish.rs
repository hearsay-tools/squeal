//! Publication of a runtime tree into the store (`src/harness/codex/adapter/publish.ts`): a
//! whole, validated tree retained as `<data>/versions/<version>` by one rename. Retention has
//! no lock; selection takes the store's.

use std::fs;
use std::io::Write;
use std::path::Path;

use sha2::{Digest, Sha256};

use super::hash::hex;
use super::manifest::{
    Manifest, RUNTIME_MANIFEST, RuntimeError, check_bytes, same_payload, verify_tree,
};
use super::store::runtime_root;

pub(super) fn unwritable(data: &Path, error: &dyn std::fmt::Display) -> RuntimeError {
    RuntimeError::new(
        "unwritable-data",
        format!(
            "Squeal cannot write its runtime store under {}: {error}",
            data.display()
        ),
    )
}

pub(super) fn sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// Retains `source` whole as `<data>/versions/<version>` (`publishRuntime` without `select`):
/// staged under a private name, every byte hashed as it is copied, then renamed into place.
pub(super) fn publish(source: &Path, data: &Path, node: Option<&str>) -> Result<(), RuntimeError> {
    let (manifest, text, files) = verify_tree(source, node)?;
    let root = runtime_root(data, &manifest.version);
    if held(&root, &manifest, node)? == Held::Same {
        return Ok(());
    }
    let versions = data.join("versions");
    let staged = versions.join(format!(".{}.{}.tmp", manifest.version, std::process::id()));
    fs::create_dir_all(&versions).map_err(|e| unwritable(data, &e))?;
    remove(&staged).map_err(|e| unwritable(data, &e))?;
    let result = stage(source, &manifest, &text, &files, &staged, data)
        .and_then(|()| place(&staged, &root, &manifest, node, data));
    let _ = remove(&staged);
    result
}

fn remove(path: &Path) -> std::io::Result<()> {
    match fs::remove_dir_all(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

fn stage(
    source: &Path,
    manifest: &Manifest,
    text: &str,
    files: &[String],
    staged: &Path,
    data: &Path,
) -> Result<(), RuntimeError> {
    let write = |path: &str, bytes: &[u8], mode: i64| -> Result<(), RuntimeError> {
        let target = staged.join(path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| unwritable(data, &e))?;
        }
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .and_then(|mut f| f.write_all(bytes))
            .map_err(|e| unwritable(data, &e))?;
        set_mode(&target, mode).map_err(|e| unwritable(data, &e))
    };
    for path in files {
        let bytes = fs::read(source.join(path)).map_err(|e| {
            RuntimeError::new(
                "invalid-runtime",
                format!("{}: {path}: {e}", source.display()),
            )
        })?;
        check_bytes(source, manifest, path, &sha256(&bytes))?;
        write(
            path.as_str(),
            &bytes,
            manifest.entry(path).map_or(0o644, |e| e.2),
        )?;
    }
    write(RUNTIME_MANIFEST, text.as_bytes(), 0o644)
}

#[cfg(unix)]
pub(super) fn set_mode(path: &Path, mode: i64) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(
        path,
        fs::Permissions::from_mode(u32::try_from(mode).unwrap_or(0o644)),
    )
}

#[cfg(not(unix))]
pub(super) fn set_mode(_: &Path, _: i64) -> std::io::Result<()> {
    Ok(())
}

/// Renames `staged` to `root`; on a collision keeps the same payload or replaces an invalid tree.
fn place(
    staged: &Path,
    root: &Path,
    manifest: &Manifest,
    node: Option<&str>,
    data: &Path,
) -> Result<(), RuntimeError> {
    for attempt in 0.. {
        match fs::rename(staged, root) {
            Ok(()) => return Ok(()),
            Err(e) if attempt > 0 || !root.exists() => return Err(unwritable(data, &e)),
            Err(_) => {}
        }
        // Another publisher placed this version first, or an invalid tree sits there.
        if held(root, manifest, node)? == Held::Same {
            return Ok(());
        }
        let name = root
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let doomed = root.with_file_name(format!(".{name}.{}.gone", std::process::id()));
        if fs::rename(root, &doomed).is_ok() {
            let _ = remove(&doomed);
        }
    }
    Ok(())
}

#[derive(PartialEq, Eq)]
enum Held {
    Absent,
    Same,
    Invalid,
}

/// What `root` holds for a publication of `manifest`; a `version-conflict` for a valid tree of
/// another payload.
fn held(root: &Path, manifest: &Manifest, node: Option<&str>) -> Result<Held, RuntimeError> {
    if !root.exists() {
        return Ok(Held::Absent);
    }
    let verified = verify_tree(root, node).and_then(|(tree, _, files)| {
        for path in &files {
            let bytes = fs::read(root.join(path))
                .map_err(|e| RuntimeError::new("invalid-runtime", e.to_string()))?;
            check_bytes(root, &tree, path, &sha256(&bytes))?;
        }
        Ok(tree)
    });
    let Ok(tree) = verified else {
        return Ok(Held::Invalid);
    };
    if same_payload(&tree, manifest) {
        return Ok(Held::Same);
    }
    Err(RuntimeError::new(
        "version-conflict",
        format!(
            "{} already holds a different Squeal runtime {}; a runtime of another payload cannot claim that version.",
            root.display(),
            manifest.version
        ),
    ))
}
