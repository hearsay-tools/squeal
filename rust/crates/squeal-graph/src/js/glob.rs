use super::tsconfig::normalize;
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(super) const ALIASES: &[(&str, &[&str])] = &[
    (".js", &[".ts", ".tsx", ".js"]),
    (".mjs", &[".mts", ".mjs"]),
    (".cjs", &[".cts", ".cjs"]),
];

// Only '*' has special meaning. Each substitution stays within one directory.
fn matches(name: &str, pattern: &str) -> bool {
    let Some((first, rest)) = pattern.split_once('*') else {
        return name == pattern;
    };
    let Some(mut tail) = name.strip_prefix(first) else {
        return false;
    };
    let mut parts = rest.split('*');
    let last = parts.next_back().unwrap();
    for part in parts {
        let Some((_, remaining)) = tail.split_once(part) else {
            return false;
        };
        tail = remaining;
    }
    tail.ends_with(last)
}

pub(super) fn expand(dir: &Path, pattern: &str, tsx: bool) -> Option<Vec<PathBuf>> {
    if !pattern.starts_with("./") && !pattern.starts_with("../") {
        return None;
    }
    let path = normalize(&dir.join(pattern));
    let dir = path.parent()?;
    if dir.to_str()?.contains('*') {
        return None;
    }
    let base = path.file_name()?.to_str()?;
    let mut stems = vec![base.to_owned()];
    if tsx && let Some((ext, aliases)) = ALIASES.iter().find(|(ext, _)| base.ends_with(ext)) {
        stems = aliases
            .iter()
            .map(|e| format!("{}{e}", &base[..base.len() - ext.len()]))
            .collect();
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return Some(vec![]);
    };
    let mut paths: Vec<_> = entries
        .flatten()
        .filter(|entry| {
            stems
                .iter()
                .any(|s| matches(&entry.file_name().to_string_lossy(), s))
        })
        .map(|entry| entry.path())
        .collect();
    paths.sort();
    Some(paths)
}
