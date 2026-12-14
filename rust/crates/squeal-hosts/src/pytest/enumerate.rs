//! File discovery from disk only: no import, --collect-only or interpreter required.
use super::{
    Project,
    environment::{discover, find_config},
    text,
};
use squeal_json::JsString;
use squeal_keys::js::sort_utf16;
use squeal_policy::InputMatcher;
use squeal_worktree::WorktreeEnv;
use std::{fs, io, path::Path};

#[derive(Default, Debug)]
pub struct Listing {
    pub files: Vec<String>,
    /// norecursedirs subtrees with a matching test. The engine can name them in a note.
    pub skipped: Vec<String>,
}
fn matcher(patterns: &[String]) -> io::Result<InputMatcher> {
    let globs = patterns.iter().map(JsString::from).collect::<Vec<_>>();
    InputMatcher::new(&globs).map_err(|e| io::Error::other(e.to_string()))
}
fn base(pattern: &str) -> &str {
    let mut end = 0;
    for component in pattern.split_inclusive('/') {
        if !component.ends_with('/') || component.contains(['*', '?', '[', '{']) {
            break;
        }
        end += component.len();
    }
    &pattern[..end]
}

pub fn list_test_files(tree: &WorktreeEnv, p: &Project) -> io::Result<Listing> {
    let cwd = p.directory(tree)?;
    let config = find_config(tree.root(), &cwd)?;
    let args = |key: &str, defaults: &[&str]| {
        config
            .as_ref()
            .and_then(|c| c.get(key))
            .map(<[String]>::to_vec)
            .unwrap_or_else(|| defaults.iter().map(|s| s.to_string()).collect())
    };
    let ignore = args(
        "norecursedirs",
        &[
            ".*",
            "*.egg",
            "_darcs",
            "build",
            "CVS",
            "dist",
            "node_modules",
            "venv",
            "{arch}",
        ],
    );
    let names = args("python_files", &["test_*.py", "*_test.py"]);
    let explicit = !p.include.is_empty();
    let mut patterns = p.include.clone();
    if !explicit {
        for path in args("testpaths", &[]) {
            let rel = Path::new(&path)
                .strip_prefix(&cwd)
                .unwrap_or(Path::new(&path));
            let name = text(rel);
            if !cwd.join(rel).is_dir() {
                patterns.push(name.clone());
            }
            patterns.push(format!("{}/**", name.trim_end_matches('/')));
        }
        if patterns.is_empty() {
            patterns.push("**".into());
        }
    }
    let opted = patterns
        .iter()
        .filter(|s| base(s).split('/').any(|c| c == "__pypackages__"))
        .cloned()
        .collect::<Vec<_>>();
    let bases = patterns
        .iter()
        .map(|s| cwd.join(base(s)))
        .collect::<Vec<_>>();
    let include = matcher(&patterns)?;
    let exclude = matcher(&p.exclude)?;
    let pdm = matcher(&opted)?;
    let env = discover(tree, p).ok().map(|d| d.env);
    let mut pending = vec![(cwd.clone(), None::<String>)];
    let mut listing = Listing::default();
    while let Some((dir, skipped)) = pending.pop() {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let path = entry.path();
            let rel = text(path.strip_prefix(&cwd).unwrap());
            let dependency = rel.split('/').any(|s| s == "__pypackages__");
            if kind.is_dir() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if matches!(&*name, ".git" | "__pycache__")
                    || env.as_ref() == Some(&path)
                    || path.join("pyvenv.cfg").exists()
                    || (dependency && opted.is_empty())
                    || !bases
                        .iter()
                        .any(|b| path.starts_with(b) || b.starts_with(&path))
                {
                    continue;
                }
                let mut skip = skipped.clone();
                if skip.is_none()
                    && !bases.iter().any(|b| b.starts_with(&path))
                    && ignore.iter().any(|g| fnmatch(g, &path))
                {
                    skip = Some(text(path.strip_prefix(tree.root()).unwrap()));
                }
                if skip.is_some() && (name.starts_with('.') || name == "node_modules") {
                    continue;
                }
                pending.push((path, skip));
            } else if kind.is_file()
                && include.matches(&rel)
                && !exclude.matches(&rel)
                && (!dependency || pdm.matches(&rel))
            {
                let matches = names.iter().any(|g| fnmatch(g, &path));
                if let Some(dir) = &skipped {
                    if matches {
                        listing.skipped.push(dir.clone());
                        break;
                    }
                } else if explicit || matches {
                    listing
                        .files
                        .push(text(path.strip_prefix(tree.root()).unwrap()));
                }
            }
        }
    }
    sort_utf16(&mut listing.files);
    sort_utf16(&mut listing.skipped);
    listing.skipped.dedup();
    Ok(listing)
}

// pytest fnmatch_ex: '*' also consumes '/', patterns without '/' see just the basename.
fn fnmatch(pattern: &str, path: &Path) -> bool {
    let path = if pattern.contains('/') {
        text(path)
    } else {
        path.file_name().unwrap().to_string_lossy().into_owned()
    };
    let pattern = if pattern.contains('/') && !pattern.starts_with('/') {
        format!("*/{pattern}")
    } else {
        pattern.to_owned()
    };
    let units = path.encode_utf16().collect::<Vec<_>>();
    let mut matched = vec![false; units.len() + 1];
    matched[0] = true;
    let p = pattern.encode_utf16().collect::<Vec<_>>();
    let mut i = 0;
    while i < p.len() {
        let c = p[i];
        i += 1;
        if c == 42 {
            for j in 1..matched.len() {
                matched[j] |= matched[j - 1];
            }
            continue;
        }
        let mut class = None;
        if c == 91 {
            let start = i + usize::from(p.get(i) == Some(&33));
            if let Some(end) = (start + 1..p.len()).find(|&j| p[j] == 93) {
                class = Some((&p[start..end], start != i));
                i = end + 1;
            }
        }
        for (j, &unit) in units.iter().enumerate().rev() {
            let hit = class.map_or(c == 63 || c == unit, |(set, neg)| in_set(set, unit) != neg);
            matched[j + 1] = matched[j] && hit;
        }
        matched[0] = false;
    }
    matched[units.len()]
}
fn in_set(mut set: &[u16], u: u16) -> bool {
    while !set.is_empty() {
        if let [a, 45, b, rest @ ..] = set {
            if (*a..=*b).contains(&u) {
                return true;
            }
            set = rest;
        } else if set[0] == u {
            return true;
        } else {
            set = &set[1..];
        }
    }
    false
}
