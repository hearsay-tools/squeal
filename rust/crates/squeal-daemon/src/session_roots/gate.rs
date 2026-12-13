//! The pre-routing --if-squeal test. Admission grants no location authority.
use super::paths;
use squeal_hooks::Harness;
use squeal_json::JsString;
use std::fs::OpenOptions;
use std::io::Read;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

/// Pass the actual entry basename (without .mjs), PWD and unmodified bounded stdin.
/// False means exit 0 without output or session lookup. C/X need no stdin here.
pub fn fast_gate(
    harness: Harness,
    name: &str,
    cwd: &Path,
    project: Option<&JsString>,
    stdin: &[u8],
) -> bool {
    use Harness::*;
    let admitted = |path: &str| paths::resolve(cwd, Path::new(path)).is_ok_and(|dir| in_use(&dir));
    let pwd = || cwd.is_absolute() && paths::resolve(cwd, cwd).is_ok_and(|dir| in_use(&dir));
    match (harness, name) {
        (ClaudeCode, "pre-tool-use" | "post-tool-batch") => {
            project.and_then(JsString::as_str).is_some_and(admitted) || pwd()
        }
        (Codex, "pre-tool-use" | "post-tool-use") => pwd(),
        (Antigravity, "pre-invocation" | "pre-tool-use" | "stop" | "stop-slow") => {
            payload_cwd(stdin).is_none_or(admitted)
        }
        (Pi | OpenCode, _) | (_, "") => false,
        _ => true,
    }
}

// Match the shell's LC_ALL=C byte offset, not JSON semantics or character count.
fn payload_cwd(bytes: &[u8]) -> Option<&str> {
    const KEY: &[u8] = b"\"cwd\":\"";
    let offset = bytes.windows(KEY.len()).take(4096).position(|w| w == KEY)?;
    let tail = &bytes[offset + KEY.len()..];
    let value = tail.split(|b| *b == b'"').next()?;
    if value.is_empty() || value.contains(&b'\\') {
        return None;
    }
    std::str::from_utf8(value).ok()
}

fn in_use(start: &Path) -> bool {
    let config = |dir: &Path| {
        dir.join("squeal.config.json")
            .symlink_metadata()
            .is_ok_and(|m| m.is_file())
    };
    if config(start) {
        return true;
    }
    let Ok(Some(root)) = paths::nearest(start) else {
        return false;
    };
    config(root)
        || common(root).is_some_and(|dir| {
            let scratch = dir.join("squeal-dev");
            scratch.symlink_metadata().is_ok_and(|m| m.is_dir())
                && scratch
                    .join("development-v1")
                    .symlink_metadata()
                    .is_ok_and(|m| m.is_file() && m.nlink() == 1)
        })
}

// The gate, unlike Scratch::validate_root, also accepts relative gitdir pointers
// and absolute commondir. Never follow a symlink or probe a live store.
fn common(root: &Path) -> Option<PathBuf> {
    let dot = root.join(".git");
    if dot.symlink_metadata().ok()?.is_dir() {
        return Some(dot);
    }
    let pointer = line(&dot)?;
    let target = pointer.strip_prefix("gitdir:")?.trim_start_matches(' ');
    let git = paths::resolve(root, Path::new(target)).ok()?;
    let common = git.join("commondir");
    match common.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(git),
        Ok(_) => paths::resolve(&git, Path::new(&line(&common)?)).ok(),
        _ => None,
    }
}

fn line(path: &Path) -> Option<String> {
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.nlink() != 1 || meta.len() > 8192 {
        return None;
    }
    let mut text = String::new();
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .ok()?
        .take(8193)
        .read_to_string(&mut text)
        .ok()?;
    if text.ends_with('\n') {
        text.pop();
    }
    (!text.contains(['\n', '\r', '\0']) && text.len() <= 8192).then_some(text)
}
