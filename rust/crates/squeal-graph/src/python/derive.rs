//! File-only model of the editable roots installed by uv sync.
use super::{
    layout,
    project::{self, Value},
    setup,
};
use squeal_keys::js::{compare_utf16, sort_utf16};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Component, Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finder {
    Setuptools,
    Editables,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappedModule {
    pub module: String,
    pub path: PathBuf,
    pub finder: Finder,
}
#[derive(Debug, Default)]
pub struct DerivedRoots {
    pub pth_paths: Vec<PathBuf>,
    pub mapped: Vec<MappedModule>,
    pub notes: Vec<String>,
}

pub(super) fn clean(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

pub(super) fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    sort_utf16(&mut names);
    names
}

pub(super) fn normalize(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        if matches!(c, '-' | '_' | '.') {
            if !out.ends_with('_') {
                out.push('_');
            }
        } else {
            out.push(c);
        }
    }
    out
}
pub(super) fn name(project: &Value) -> Option<&str> {
    project
        .string("project.name")
        .or_else(|| project.string("tool.poetry.name"))
}
fn is_package(project: &Value) -> bool {
    project
        .flag("tool.uv.package")
        .unwrap_or_else(|| project.get("build-system.build-backend").is_some())
}
fn read(dir: &Path, notes: &mut Vec<String>) -> Option<Value> {
    let path = dir.join("pyproject.toml");
    let mut doc = match fs::read_to_string(&path) {
        Ok(text) => match project::parse(&text) {
            Ok(doc) => doc,
            Err(line) => {
                notes.push(format!(
                    "{} does not parse: invalid TOML at line {line}",
                    path.display()
                ));
                return None;
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Value::default(),
        Err(e) => {
            notes.push(format!("{}: {e}", path.display()));
            return None;
        }
    };
    setup::supplement(dir, &mut doc);
    Some(doc)
}

fn matches(part: &str, mut name: &str) -> bool {
    let mut pieces = part.split('*');
    let Some(rest) = name.strip_prefix(pieces.next().unwrap_or("")) else {
        return false;
    };
    name = rest;
    let Some(last) = pieces.next_back() else {
        return name.is_empty();
    };
    let Some(rest) = name.strip_suffix(last) else {
        return false;
    };
    name = rest;
    for piece in pieces {
        let Some((_, tail)) = name.split_once(piece) else {
            return false;
        };
        name = tail;
    }
    true
}

fn workspace(
    root: &Path,
    top: &Value,
    notes: &mut Vec<String>,
) -> HashMap<String, (PathBuf, Value)> {
    let mut members = HashMap::new();
    for pattern in top.strings("tool.uv.workspace.members") {
        let mut dirs = vec![root.to_owned()];
        for part in pattern.split('/') {
            if part == ".." {
                dirs.clear();
                break;
            }
            let mut next = vec![];
            for dir in dirs {
                if part.contains('*') {
                    next.extend(
                        names(&dir)
                            .iter()
                            .filter(|n| matches(part, n))
                            .map(|n| dir.join(n)),
                    );
                } else {
                    next.push(dir.join(part));
                }
            }
            dirs = next;
        }
        for dir in dirs {
            if dir.is_dir()
                && let Some(doc) = read(&dir, notes)
                && let Some(name) = name(&doc)
            {
                members.insert(normalize(name), (dir, doc));
            }
        }
    }
    members
}

fn dependencies(project: &Value) -> Vec<String> {
    project
        .strings("project.dependencies")
        .into_iter()
        .chain(project.strings("dependency-groups.dev"))
        .filter(|s| s.starts_with(|c: char| c.is_ascii_alphanumeric()))
        .map(|s| {
            normalize(
                s.split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '-' | '_' | '.'))
                    .next()
                    .unwrap_or_default(),
            )
        })
        .collect()
}

pub fn derive_roots(root: &Path) -> DerivedRoots {
    let mut out = DerivedRoots::default();
    let Some(top) = read(root, &mut out.notes) else {
        return out;
    };
    let members = workspace(root, &top, &mut out.notes);
    let mut entries = vec![];
    let mut installed = HashSet::new();
    let mut seen = HashSet::new();
    if name(&top).is_some() && is_package(&top) {
        installed.insert(root.to_owned());
        layout::add(root, root, &top, &mut out, &mut entries);
    }
    // Walk dependencies depth-first, including editable path sources at their
    // position in the walk. The first finder mapping for a name wins.
    let mut todo: Vec<_> = dependencies(&top)
        .into_iter()
        .rev()
        .map(|dep| (root, &top, dep))
        .collect();
    while let Some((dir, project, dep)) = todo.pop() {
        if !seen.insert(dep.clone()) {
            continue;
        }
        let source = project
            .get("tool.uv.sources")
            .or_else(|| top.get("tool.uv.sources"))
            .and_then(Value::table)
            .and_then(|table| {
                table
                    .iter()
                    .find(|(k, _)| normalize(k) == dep)
                    .map(|(_, v)| v)
            });
        if let Some((path, member)) = members.get(&dep)
            && source.is_none_or(|s| s.flag("workspace") == Some(true))
        {
            if is_package(member) && installed.insert(path.clone()) {
                layout::add(root, path, member, &mut out, &mut entries);
            }
            todo.extend(
                dependencies(member)
                    .into_iter()
                    .rev()
                    .map(|d| (path.as_path(), member, d)),
            );
        } else if let Some(s) = source
            && s.flag("editable") == Some(true)
            && let Some(rel) = s.string("path")
        {
            let path = clean(&dir.join(rel));
            if !path.starts_with(root) || path == root {
                out.notes.push(format!(
                    "editable path source {dep} outside the worktree: {rel}"
                ));
            } else if installed.insert(path.clone())
                && let Some(doc) = read(&path, &mut out.notes)
                && name(&doc).is_some()
            {
                layout::add(root, &path, &doc, &mut out, &mut entries);
            }
        }
    }
    entries.sort_by(|a, b| compare_utf16(&a.0, &b.0));
    for (_, path) in entries {
        let path = clean(&path);
        if path.is_dir() && !out.pth_paths.contains(&path) {
            out.pth_paths.push(path);
        }
    }
    out
}
