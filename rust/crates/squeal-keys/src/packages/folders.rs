//! The two stale-lockfile readers share the package hierarchy, but npm
//! sorts the final list by path and pnpm visits sorted roots depth first.
use super::{EntryKind, Install, entries};
use crate::digest::sha256_text;
use crate::js::{compare_utf16, sort_utf16};
use squeal_json::{Value, array, parse, to_string};
use std::io;

#[derive(Default)]
pub(super) struct Stale {
    pub unlisted: Vec<String>,
    pub newer: Vec<String>,
    pub missing: Vec<String>,
    pub skipped: Vec<String>,
}

impl Stale {
    pub fn reason(self) -> Option<String> {
        let mut reasons = vec![];
        for (label, mut paths) in [
            ("not listed in it", self.unlisted),
            ("newer than it", self.newer),
            ("missing", self.missing),
            ("installed though skipped", self.skipped),
        ] {
            sort_utf16(&mut paths);
            if let Some((first, rest)) = paths.split_first() {
                let more = if rest.is_empty() {
                    String::new()
                } else {
                    format!(" and {} more", rest.len())
                };
                reasons.push(format!("{label}: {first}{more}"));
            }
        }
        (!reasons.is_empty()).then(|| reasons.join("; "))
    }
}

pub(super) fn names(
    install: &Install,
    modules: &str,
    pnpm: bool,
) -> io::Result<Vec<(String, EntryKind)>> {
    let list = |dir: &str| {
        let result = entries(install.source, &install.path(dir));
        if pnpm {
            Ok(result.unwrap_or_default())
        } else {
            result
        }
    };
    let mut names = vec![];
    for (name, kind) in list(modules)? {
        if name.starts_with('.') {
            continue;
        }
        if name.starts_with('@') && kind == EntryKind::Directory {
            for (child, kind) in list(&format!("{modules}/{name}"))? {
                names.push((format!("{name}/{child}"), kind));
            }
        } else {
            names.push((name, kind));
        }
    }
    if !pnpm {
        names.retain(|(_, kind)| matches!(kind, EntryKind::Link | EntryKind::Directory));
    }
    names.sort_by(|a, b| compare_utf16(&a.0, &b.0));
    Ok(names)
}

pub(super) struct Folder {
    pub path: String,
    link: bool,
}

pub(super) fn folders(
    install: &Install,
    roots: Vec<String>,
    pnpm: bool,
) -> io::Result<Vec<Folder>> {
    let mut folders = vec![];
    for root in roots {
        let mut stack = vec![];
        let children = |modules: &str| -> io::Result<Vec<Folder>> {
            Ok(names(install, modules, pnpm)?
                .into_iter()
                .rev()
                .map(|(name, kind)| Folder {
                    path: format!("{modules}/{name}"),
                    link: kind == EntryKind::Link,
                })
                .collect())
        };
        stack.extend(children(&root)?);
        while let Some(folder) = stack.pop() {
            if !folder.link {
                stack.extend(children(&format!("{}/node_modules", folder.path))?);
            }
            folders.push(folder);
        }
    }
    if !pnpm {
        folders.sort_by(|a, b| compare_utf16(&a.path, &b.path));
    }
    Ok(folders)
}

pub(super) fn fingerprint(
    install: &Install,
    encoding: &str,
    folders: Vec<Folder>,
) -> io::Result<String> {
    let mut rows = vec![];
    for Folder { path, link } in folders {
        let full = install.path(&path);
        rows.push(if link {
            array![path, "link", install.source.read_link(&full)?]
        } else {
            // An unreadable or malformed manifest contributes two nulls.
            let manifest = install
                .source
                .read(&format!("{full}/package.json"))
                .ok()
                .flatten()
                .and_then(|bytes| parse(&String::from_utf8_lossy(&bytes)).ok())
                .unwrap_or(Value::Null);
            array![path, manifest["name"].clone(), manifest["version"].clone()]
        });
    }
    Ok(sha256_text(&to_string(&array![encoding, rows])))
}
