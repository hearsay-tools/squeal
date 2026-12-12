//! The runner-host client's worktree (021 D10, 032 D14).

use squeal_json::JsString;
use std::collections::HashSet;

fn inside_root(path: &str) -> bool {
    !path.contains('\0')
        && path.split('/').next() != Some(".git")
        && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

/// Literal git argv, or `None` for a whole-tree listing. As in Node, lone
/// surrogates count as U+FFFD on argv, but can never name a member below.
pub fn tree_pathspecs(paths: &[JsString]) -> Option<Vec<String>> {
    const PREFIX: &str = ":(literal)";
    let mut seen = HashSet::new();
    let mut specs = Vec::new();
    let mut bytes = 0;
    for path in paths {
        let text = path.to_string_lossy();
        if !inside_root(&text) || !seen.insert(path) {
            continue;
        }
        bytes += PREFIX.len() + text.len() + 1;
        if seen.len() > 256 || bytes > 16 * 1024 {
            return None;
        }
        specs.push(format!("{PREFIX}{text}"));
    }
    Some(specs)
}

/// Match git's raw names exactly, once each, in request order. Never let a
/// non-UTF-8 name select the ignored file spelled with a replacement character.
pub fn tree_members<'a>(paths: &[JsString], names: impl Iterator<Item = &'a [u8]>) -> Vec<String> {
    let mut listed: HashSet<_> = names.collect();
    paths
        .iter()
        .filter_map(JsString::as_str)
        .filter(|path| inside_root(path) && listed.remove(path.as_bytes()))
        .map(str::to_owned)
        .collect()
}
