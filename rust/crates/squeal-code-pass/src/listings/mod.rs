//! Bounded `listing-pathspecs` keeper checks (`src/core/run-evidence/listings.ts`, row 032-27).

mod git;
mod links;
mod moves;
pub use links::linked_files;
pub use moves::listing_moves;
mod names;
pub use names::*;

use std::collections::HashSet;

/// Unique directories in observation order. The root listing `./` asks Git for `.`.
pub fn listing_directories<'a>(listings: &[&'a str]) -> Vec<&'a str> {
    let mut seen = HashSet::new();
    listings
        .iter()
        .map(|listing| match listing.strip_suffix('/') {
            None | Some("") => ".",
            Some(dir) => dir,
        })
        .filter(|dir| seen.insert(*dir))
        .collect()
}

/// Arguments following the `ls-files` options, empty for the whole-tree fallback.
pub fn listing_pathspecs<'a>(directories: &[&'a str]) -> Vec<&'a str> {
    if fits_pathspecs(directories) {
        std::iter::once("--")
            .chain(directories.iter().copied())
            .collect()
    } else {
        Vec::new()
    }
}

/// The listings among the observed paths, in first-seen order.
pub fn listings_among<'a>(paths: &[&'a str]) -> Vec<&'a str> {
    unique(paths.iter().copied().filter(|path| path.ends_with('/')))
}

/// Snapshot the stat cache's `(path, hash)` entries used to hash these listings.
/// Ignored files watched explicitly are not listing members.
pub fn files_below<'a>(
    cache: impl IntoIterator<Item = (&'a str, Option<&'a str>)>,
    extra: &[&str],
    listings: &[&str],
) -> Vec<&'a str> {
    if listings.is_empty() {
        return Vec::new();
    }
    let ignored: HashSet<_> = extra.iter().copied().collect();
    let asked: HashSet<_> = listings.iter().copied().collect();
    unique(cache.into_iter().filter_map(|(path, hash)| {
        (!hash?.is_empty()
            && !ignored.contains(path)
            && ancestors(path.as_bytes()).any(|p| asked.contains(p)))
        .then_some(path)
    }))
}

fn unique<'a>(paths: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut seen = HashSet::new();
    paths.filter(|path| seen.insert(*path)).collect()
}

// A non-UTF-8 basename can move a UTF-8 directory, but an invalid directory
// prefix must never name the directory containing a literal U+FFFD instead.
fn ancestors(path: &[u8]) -> impl Iterator<Item = &str> {
    std::iter::once("./").chain(path.iter().enumerate().filter_map(|(i, b)| {
        if *b != b'/' {
            return None;
        }
        if i == 0 {
            Some("./")
        } else {
            text_name(&path[..=i])
        }
    }))
}

/// A change from the selected worktree's revision range, oldest first.
#[derive(Clone, Copy, Debug)]
pub struct FileChange<'a> {
    pub path: &'a str,
    pub old_hash: Option<&'a str>,
    pub new_hash: Option<&'a str>,
}

/// Evidence from changes after selection, flattened in revision order (`None` without a daemon).
/// Regular adds and deletes always count. Scratch paths count too, but only their
/// net presence change moves a listing consulted by this run.
pub fn changed_during<'a>(changes: Option<&[FileChange<'a>]>, listings: &[&str]) -> Vec<&'a str> {
    use std::collections::HashMap;
    let mut scratch = HashMap::new();
    let mut paths = Vec::new();
    for change in changes.unwrap_or_default() {
        let path = change.path;
        paths.push(path);
        if is_editor_scratch(path) {
            scratch
                .entry(path)
                .or_insert((change.old_hash.is_some(), false))
                .1 = change.new_hash.is_some();
        } else if change.old_hash.is_none() || change.new_hash.is_none() {
            paths.extend(ancestors(path.as_bytes()));
        }
    }
    let mut changed = unique(paths.into_iter());
    let asked: HashSet<_> = listings.iter().copied().collect();
    let moved = unique(
        changed
            .iter()
            .copied()
            .filter(|path| scratch.get(path).is_some_and(|(before, now)| before != now))
            .flat_map(|path| ancestors(path.as_bytes()))
            .filter(|listing| asked.contains(listing)),
    );
    changed.extend(moved);
    changed
}

fn is_editor_scratch(path: &str) -> bool {
    // JavaScript's regex `.` excludes the four line terminators.
    let newline = |c| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
    let name = path.rsplit('/').next().unwrap_or_default();
    if name == "4913"
        || name
            .strip_prefix(".#")
            .and_then(|s| s.chars().next())
            .is_some_and(|c| !newline(c))
    {
        return true;
    }
    matches!(name.as_bytes(), [b'.', stem @ .., b'.', b's', b'w', b'a'..=b'p'] if !stem.is_empty() && !name.contains(newline))
}
