//! Compare a program lookup with the worker's stat, or its observed bytes for a racy stat.
use super::*;
use rustix::fs::{Dir, FileType, readlinkat};
use squeal_json::number;
use squeal_keys::js::{sort_utf16, stat_ms};
use std::{fs::File, os::unix::fs::MetadataExt};
fn path_state(file: Option<&File>) -> String {
    let Some(s) = file.and_then(|f| f.metadata().ok()) else {
        return "missing".into();
    };
    format!(
        "{}:{}:{}:{}",
        number(stat_ms(s.mtime(), s.mtime_nsec())),
        number(stat_ms(s.ctime(), s.ctime_nsec())),
        number(s.size() as f64),
        number(s.ino() as f64)
    )
}
fn entries(dir: &File) -> Option<String> {
    let mut list = vec![];
    for e in Dir::read_from(dir).ok()? {
        let e = e.ok()?;
        let name = e.file_name().to_string_lossy();
        if matches!(name.as_ref(), "." | "..") {
            continue;
        }
        list.push(match e.file_type() {
            FileType::Symlink => {
                let target = readlinkat(dir, e.file_name(), Vec::new()).ok()?;
                format!("l {name} {}", target.to_string_lossy())
            }
            FileType::Directory => format!("d {name}"),
            _ => format!("f {name}"),
        });
    }
    sort_utf16(&mut list);
    Some(list.join("\n"))
}
pub(super) fn lookup_moved(root: &Path, path: &str, record: &str, format: ObjectFormat) -> bool {
    let Some((state, read)) = record.split_once('\n') else {
        return true;
    };
    let file = source::lookup(root, path).ok();
    let now = path_state(file.as_ref());
    if now == state {
        return false;
    }
    if now == "missing" || state == "missing" || read.is_empty() {
        return true;
    }
    if let Some(expected) = read.strip_prefix('#') {
        return !source::read(root, path).is_ok_and(|b| blob_hash(&b, format) == expected);
    }
    file.as_ref().and_then(entries).as_deref() != Some(read)
}
pub(super) fn config(tool: LintTool, path: &str) -> bool {
    if tool == LintTool::Oxlint {
        return oxlint::is_oxlint_config_input(path);
    }
    matches!(
        path.rsplit('/')
            .next()
            .unwrap_or_default()
            .strip_prefix("eslint.config."),
        Some("js" | "cjs" | "mjs" | "ts" | "cts" | "mts")
    )
}
/// The config of a tool, an installed package or what git records of an install.
pub(crate) fn settings(path: &str) -> bool {
    under_modules(path)
        || install(path)
        || [LintTool::Oxlint, LintTool::Eslint]
            .iter()
            .any(|&t| config(t, path))
}
pub(super) fn install(path: &str) -> bool {
    [
        "pnpm-lock.yaml",
        "package-lock.json",
        "npm-shrinkwrap.json",
        "yarn.lock",
        "bun.lock",
        "bun.lockb",
        "node_modules/.package-lock.json",
        "node_modules/.yarn-state.yml",
        ".pnp.cjs",
        ".pnp.js",
        "node_modules/.yarn-integrity",
        "node_modules/.pnpm/lock.yaml",
        ".rush/temp/shrinkwrap-deps.json",
    ]
    .iter()
    .any(|name| Path::new(path).ends_with(name))
}
