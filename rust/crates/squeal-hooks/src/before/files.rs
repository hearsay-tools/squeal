//! Complete selections only. Order is the listing's except for explicit node:test arguments.
use super::Command;
use squeal_text::{posix::normalize, views::TestFileRef, work::next_step_text::posix_relative};
use std::collections::{HashMap, HashSet};

pub struct Listing<'a> {
    pub files: &'a [TestFileRef],
    /// All project names from the live policy, not just projects in the tool's directory.
    pub configured: &'a [&'a str],
    pub omitted: Option<usize>,
    pub vitest_excludes: bool,
    /// By project, the folder from which Vitest matches a filter: `test.dir`, or
    /// else the root, from the worktree. No entry: not known.
    pub filters_from: &'a [(String, String)],
    pub matching: &'a dyn Matching,
}

/// Pure lookups. `None` means unavailable or invalid, never a negative match.
pub trait Matching {
    /// `new RegExp(pattern, "i").test(absolute)` on the original (not normalized) argument.
    fn jest(&self, pattern: &str, absolute: &str) -> Option<bool>;
    /// `text.toLocaleLowerCase()` under the command's locale.
    fn lower(&self, text: &str) -> Option<String>;
}

/// For ordinary paths under default Unicode lowercasing. Supply explicit JS facts for
/// locale-specific casing and Jest patterns beyond ASCII literals and the dot wildcard.
pub struct Ordinary;
impl Matching for Ordinary {
    fn jest(&self, pattern: &str, absolute: &str) -> Option<bool> {
        if pattern.is_empty()
            || !pattern.is_ascii()
            || pattern.contains([
                '^', '$', '\\', '*', '+', '?', '(', ')', '[', ']', '{', '}', '|',
            ])
        {
            return None;
        }
        // No `u` or `s`: dot consumes one UTF-16 unit except a line terminator. JS's
        // non-Unicode canonicalization never maps a non-ASCII unit to an ASCII letter.
        let units: Vec<_> = absolute.encode_utf16().collect();
        Some(units.windows(pattern.len()).any(|part| {
            pattern.bytes().zip(part).all(|(p, &c)| {
                if p == b'.' {
                    !matches!(c, 10 | 13 | 0x2028 | 0x2029)
                } else {
                    c < 128 && (c as u8).eq_ignore_ascii_case(&p)
                }
            })
        }))
    }
    fn lower(&self, text: &str) -> Option<String> {
        Some(text.to_lowercase())
    }
}

pub(super) fn absolute(dir: &str, path: &str) -> String {
    let path = if path.starts_with('/') {
        normalize(path)
    } else {
        normalize(&format!("{dir}/{path}"))
    };
    if path.len() > 1 {
        path.trim_end_matches('/').to_owned()
    } else {
        path
    }
}

fn vitest(root: &str, listing: &Listing<'_>, filters: &[String]) -> Option<Vec<usize>> {
    if listing.omitted != Some(0) || listing.vitest_excludes {
        return None;
    }
    let mut own = Vec::new();
    let mut project = None;
    let mut unique = HashSet::new();
    for (i, file) in listing.files.iter().enumerate() {
        let name = file.project.as_str()?;
        if listing.configured.contains(&name) {
            continue;
        }
        if project.replace(name).is_some_and(|p| p != name) || !unique.insert(&file.path) {
            return None;
        }
        own.push(i);
    }
    if own.is_empty() {
        return None;
    }
    if filters.is_empty() {
        return Some(own);
    }
    let known = listing
        .filters_from
        .iter()
        .find(|(p, _)| Some(p.as_str()) == project);
    let from = known.map_or(root.to_owned(), |(_, dir)| absolute(root, dir));
    let from = from.into();
    let m = listing.matching;
    let mut paths = Vec::new();
    for &i in &own {
        let file = absolute(root, listing.files[i].path.as_str()?);
        let path = posix_relative(&from, &file.as_str().into());
        paths.push((file, m.lower(path.as_str()?)?));
    }
    let shared = match known {
        Some(_) => Vec::new(),
        None => shared_folders(&paths),
    };
    let mut selected = HashSet::new();
    let mut elsewhere = HashSet::new();
    for filter in filters {
        let rel = posix_relative(&from, &absolute(root, filter).into());
        let mut rel = rel.as_str()?.to_owned();
        if filter.ends_with('/') {
            rel.push('/');
        }
        let raw = m.lower(filter)?;
        let rel = m.lower(&rel)?;
        let from_shared: Vec<_> = shared.iter().filter_map(|d| rel.strip_prefix(d)).collect();
        let mut hit = false;
        for (&i, (file, path)) in own.iter().zip(&paths) {
            if from_shared.iter().any(|r| path.contains(r)) {
                elsewhere.insert(i);
            }
            if (filter.starts_with('/') && file.starts_with(filter))
                || path.contains(&raw)
                || path.contains(&rel)
            {
                selected.insert(i);
                hit = true;
            }
        }
        if !hit {
            return None;
        }
    }
    // Vitest may run more than the answer would name.
    if !elsewhere.is_subset(&selected) {
        return None;
    }
    own.retain(|i| selected.contains(i));
    Some(own)
}

/// The folders, each with its `/`, that hold every one of the lowercase `paths`. Where no runner
/// said from which folder Vitest matches a filter, it can be any of them, not the worktree.
fn shared_folders(paths: &[(String, String)]) -> Vec<&str> {
    let Some((_, first)) = paths.first() else {
        return Vec::new();
    };
    first
        .match_indices('/')
        .map(|(at, _)| &first[..=at])
        .take_while(|dir| paths.iter().all(|(_, path)| path.starts_with(dir)))
        .collect()
}

/// Indices into this exact inventory. Unknown omissions only prevent a Vitest selection.
pub fn resolve(command: &Command, root: &str, listing: &Listing<'_>) -> Option<Vec<usize>> {
    let (project, args, dir) = match command {
        Command::Vitest(filters) => return vitest(root, listing, filters),
        Command::Node { project, files } => (project, files, root),
        Command::Pytest { project, paths } => (project, paths, root),
        Command::Jest {
            project,
            dir,
            paths,
        } => (project, paths, dir.as_str()),
    };
    let mut own = Vec::new();
    let mut by_path = HashMap::new();
    for (i, file) in listing.files.iter().enumerate() {
        if file.project == project.as_str() {
            if by_path.insert(file.path.as_str()?, i).is_some() {
                return None;
            }
            own.push(i);
        }
    }
    if own.is_empty() {
        return None;
    }
    let node = matches!(command, Command::Node { .. });
    if args.is_empty() {
        return node.then_some(own);
    }
    let mut named = HashSet::new();
    let mut ordered = Vec::new();
    for arg in args {
        let path = absolute(dir, arg);
        let rel = path
            .strip_prefix(root.trim_end_matches('/'))?
            .strip_prefix('/')?;
        let &i = by_path.get(rel)?;
        if named.insert(i) {
            ordered.push(i);
        }
    }
    if node {
        return Some(ordered);
    }
    if matches!(command, Command::Jest { .. }) {
        // Even when every file was named, every expression must compile.
        for i in &own {
            let path = absolute(root, listing.files[*i].path.as_str()?);
            for pattern in args {
                if listing.matching.jest(pattern, &path)? && !named.contains(i) {
                    return None;
                }
            }
        }
    }
    own.retain(|i| named.contains(i));
    Some(own)
}
