//! `pnpm-graph.ts`: resolve through importer declarations or the virtual
//! store. A skipped optional candidate keys the lookup but does not stop it.
use super::{Pnpm, STORE};
use crate::js::sort_utf16;
use crate::packages::ancestors;
use crate::packages::segments::{Graph, Ids, PackageImport, absent};
use squeal_json::JsString;
use std::collections::HashSet;

fn version_separator(id: &str) -> Option<usize> {
    id.match_indices('@')
        .find_map(|(i, _)| (i > 0).then_some(i))
}

pub(super) fn name_of(id: &str) -> &str {
    &id[..version_separator(id)
        .unwrap_or_else(|| id.char_indices().next_back().map_or(0, |(i, _)| i))]
}

pub(super) fn without_peers(id: &str) -> &str {
    id.split_once('(').map_or(id, |(base, _)| base)
}

pub(super) fn child(name: &str, reference: &str) -> String {
    if let Some(target) = reference.strip_prefix("link:") {
        workspace("", target)
    } else if version_separator(without_peers(reference)).is_some() {
        reference.to_owned()
    } else {
        format!("{name}@{reference}")
    }
}

// posix.normalize(posix.join(dir, target)), independent of the host cwd.
pub(super) fn workspace(dir: &str, target: &str) -> String {
    let joined = if dir.is_empty() {
        target.to_owned()
    } else if target.is_empty() {
        dir.to_owned()
    } else {
        format!("{dir}/{target}")
    };
    let absolute = joined.starts_with('/');
    let mut parts = vec![];
    for part in joined.split('/') {
        match part {
            "" | "." => (),
            ".." if parts.last().is_some_and(|p| *p != "..") => {
                parts.pop();
            }
            ".." if absolute => (),
            _ => parts.push(part),
        }
    }
    let mut path = if absolute {
        "/".to_owned()
    } else {
        String::new()
    };
    path.push_str(&parts.join("/"));
    if path.is_empty() {
        path.push('.');
    }
    if joined.ends_with('/') && path != "/" {
        path.push('/');
    }
    format!("workspace:{path}")
}

fn marker(id: &str) -> bool {
    id.starts_with("workspace:") || id.starts_with("unknown:")
}

impl Pnpm<'_> {
    fn resolve(&self, from: &str, name: &JsString) -> Vec<String> {
        let prefix = format!("{STORE}/");
        let snapshot = if let Some(path) = from.strip_prefix(&prefix) {
            let folder = path.split('/').next().unwrap_or_default();
            let Some(id) = self.snapshot_of.get(folder) else {
                return vec![format!("unknown:{folder}")];
            };
            Some(id.as_str())
        } else {
            None
        };
        // A lone half cannot match a UTF-8 lockfile key, even U+FFFD.
        let Some(name) = name.as_str() else {
            return vec![];
        };
        match snapshot {
            Some(id) if name_of(id) == name => vec![id.to_owned()],
            Some(id) => self.walk(Some(id), "", name),
            None => self.walk(None, from, name),
        }
    }

    fn walk(&self, snapshot: Option<&str>, from: &str, name: &str) -> Vec<String> {
        let mut found = vec![];
        let mut stop = |candidate: String| {
            let installed = !self.skipped.contains(&candidate);
            found.push(candidate);
            installed
        };
        if let Some(id) = snapshot {
            if let Some(reference) = self.lock.snapshots[id].get(name)
                && stop(child(name, reference))
            {
                return found;
            }
            if let Some(id) = self.private.get(name)
                && stop(id.clone())
            {
                return found;
            }
        }
        for dir in ancestors(from) {
            let importer = if dir.is_empty() { "." } else { dir };
            if let Some(reference) = self
                .lock
                .importers
                .get(importer)
                .and_then(|deps| deps.get(name))
            {
                let target = match reference.strip_prefix("link:") {
                    Some(path) => workspace(dir, path),
                    None => child(name, reference),
                };
                if stop(target) {
                    return found;
                }
            }
        }
        if let Some(id) = self.public.get(name) {
            found.push(id.clone());
        }
        found
    }

    pub(super) fn folder(&self, id: &str) -> String {
        format!("{STORE}/{}/node_modules/{}", self.folders[id], name_of(id))
    }

    /// The identity prefix or a terminal marker (no scan, no expansion).
    fn base(&self, id: &str) -> Result<String, String> {
        if !self.lock.snapshots.contains_key(id) {
            return Err(format!("unknown:{id}"));
        }
        let integrity = self.lock.integrity.get(without_peers(id));
        let Some(integrity) = integrity.or_else(|| self.copied.get(id)) else {
            return Err(format!("nointegrity:{id}"));
        };
        if self.skipped.contains(id) {
            return Err(format!("skipped:{id}#{integrity}"));
        }
        Ok(format!("{id}#{integrity}"))
    }

    fn identity(&mut self, id: &str, mut base: String) -> JsString {
        let mut edges = vec![];
        for (name, reference) in &self.lock.snapshots[id] {
            let target = child(name, reference);
            if self.base(&target).is_ok()
                && self.scans.types_only(&self.install, &self.folder(&target))
            {
                edges.push(format!("{name}@types-only"));
            } else {
                edges.push(format!("{name}@{reference}"));
            }
        }
        if !edges.is_empty() {
            sort_utf16(&mut edges);
            base.push('>');
            base.push_str(&edges.join(","));
        }
        base.into()
    }

    fn closure(&mut self, start: String) -> &Ids {
        if self.closures.contains_key(&start) {
            return &self.closures[&start];
        }
        let mut found = Ids::new();
        let mut seen = HashSet::new();
        let mut stack = vec![start.clone()];
        while let Some(id) = stack.pop() {
            if !seen.insert(id.clone()) {
                continue;
            }
            if marker(&id) {
                found.insert(self.copied.marked(&id).into());
                continue;
            }
            let base = match self.base(&id) {
                Err(marker) => {
                    found.insert(marker.into());
                    continue;
                }
                Ok(base) => base,
            };
            let folder = self.folder(&id);
            if self.scans.types_only(&self.install, &folder) {
                found.insert(format!("{}@types-only", name_of(&id)).into());
                continue;
            }
            let identity = self.identity(&id, base);
            self.scans.runtime(&identity, folder);
            found.insert(identity);
            for name in self.lock.snapshots[&id].keys() {
                stack.extend(self.walk(Some(&id), "", name));
            }
        }
        self.closures.entry(start).or_insert(found)
    }
}

impl Graph for Pnpm<'_> {
    fn fresh(&self) -> Box<dyn Graph + '_> {
        Box::new(self.clone())
    }

    fn identities(&mut self, imports: &[PackageImport]) -> Ids {
        let mut found = Ids::new();
        for entry in imports {
            let local = self.install.local(&entry.from);
            let targets = local
                .map(|from| self.resolve(from, &entry.name))
                .unwrap_or_default();
            if targets.is_empty() {
                found.insert(absent(local.unwrap_or(&entry.from), &entry.name));
            }
            for id in targets {
                if marker(&id) {
                    found.insert(self.copied.marked(&id).into());
                } else if entry.manifest {
                    let identity = match self.base(&id) {
                        Ok(base) => self.identity(&id, base),
                        Err(marker) => marker.into(),
                    };
                    found.insert(identity);
                } else {
                    found.extend(self.closure(id).iter().cloned());
                }
            }
        }
        found
    }

    fn opaque(&mut self, identity: &JsString) -> bool {
        identity
            .as_str()
            .is_some_and(|s| s.starts_with("unknown:") || s.starts_with("nointegrity:"))
            || self.scans.opaque(&self.install, identity)
    }
}
