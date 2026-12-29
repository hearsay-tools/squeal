//! pnpm's isolated layout (`pnpm-install.ts`). Only trust a graph when
//! its snapshot folders and every link a lookup walks through agree.
mod graph;
mod lock;

use super::copied::Copied;
use super::folders::{Stale, fingerprint, folders, names};
use super::scans::Scans;
use super::segments::Ids;
use super::{EntryKind, Install, PNPM, Reading};
use crate::digest::sha256_text;
use crate::js::sorted_unique;
use graph::{child, name_of, without_peers, workspace};
use lock::{Edges, Lock};
use squeal_json::{JsString, Value, parse};
use std::collections::{HashMap, HashSet};
use std::io;
use std::rc::Rc;

const STORE: &str = "node_modules/.pnpm";

#[derive(Clone)]
struct Pnpm<'a> {
    install: Install<'a>,
    lock: Rc<Lock>,
    folders: Rc<HashMap<String, String>>,
    snapshot_of: Rc<HashMap<String, String>>,
    skipped: Rc<HashSet<String>>,
    public: Rc<Edges>,
    private: Rc<Edges>,
    scans: Scans,
    closures: HashMap<String, Ids>,
    copied: Copied,
}

pub(super) fn read<'a>(install: &Install<'a>, text: &str) -> io::Result<(Reading<'a>, Copied)> {
    let normalized = |graph| Reading::Normalized(lock::without_linked_specifiers(text), graph);
    let Some((lock, order)) = lock::parse(text) else {
        return Ok((normalized(None), Copied::default()));
    };
    let path = install.path("node_modules/.modules.yaml");
    let layout = (install.source.read(&path).ok().flatten())
        .and_then(|bytes| parse(&String::from_utf8_lossy(&bytes)).ok())
        .unwrap_or(Value::Null);
    if layout["nodeLinker"] != "isolated"
        || layout["virtualStoreDir"] != ".pnpm"
        || layout["enableGlobalVirtualStore"].as_bool() == Some(true)
    {
        let mut copied = flat(install, &lock, &layout)?;
        importer_links(install, &lock, &mut copied)?;
        return Ok((normalized(None), copied));
    }
    let mut graph = Pnpm::isolated(install, lock, order, &layout);
    let mut copied = Copied::default();
    for id in graph.lock.snapshots.keys() {
        if graph.lock.directories.contains(without_peers(id)) {
            copied.add(install, id, &graph.folder(id))?;
        }
        for (name, reference) in &graph.lock.snapshots[id] {
            if reference.starts_with("link:") {
                let path = format!("{STORE}/{}/node_modules/{name}", graph.folders[id]);
                install.link(&mut copied, &child(name, reference), &path)?;
            }
        }
    }
    importer_links(install, &graph.lock, &mut copied)?;
    if let Some(reason) = graph.stale()? {
        let roots = graph.roots();
        let folders = folders(install, roots, true)?;
        // Also a link that was made by hand.
        for folder in folders.iter().filter(|f| f.link) {
            let path = folder.path.to_string_lossy();
            install.link(&mut copied, &path, &path)?;
        }
        let stale = Reading::Stale {
            manager: "pnpm",
            reason,
            folders: fingerprint(install, "squeal-pnpm-package-folders/1", folders)?,
        };
        return Ok((stale, copied));
    }
    graph.copied = copied.clone();
    Ok((normalized(Some(Box::new(graph))), copied))
}

/// Without a graph the whole install is one key, with the packages in it that
/// came from a folder.
fn flat(install: &Install, lock: &Lock, layout: &Value) -> io::Result<Copied> {
    let mut copied = Copied::default();
    let places = layout["hoistedLocations"].as_object();
    for (id, places) in places.into_iter().flat_map(|all| all.iter()) {
        let Some(id) = id.as_str() else { continue };
        if lock.directories.contains(without_peers(id)) {
            for place in places.as_array().into_iter().flatten() {
                copied.add(install, id, place.as_str().unwrap_or_default())?;
            }
        }
    }
    Ok(copied)
}

fn importer_links(install: &Install, lock: &Lock, copied: &mut Copied) -> io::Result<()> {
    for (importer, declared) in &lock.importers {
        let dir = if importer == "." { "" } else { importer };
        for (name, reference) in declared {
            if let Some(target) = reference.strip_prefix("link:") {
                let path = format!("{}/{name}", modules(importer));
                install.link(copied, &workspace(dir, target), &path)?;
            }
        }
    }
    Ok(())
}

fn modules(importer: &str) -> String {
    if importer == "." {
        "node_modules".into()
    } else {
        format!("{importer}/node_modules")
    }
}

fn folder_name(id: &str, max: f64) -> String {
    let mut name = id.replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|', '#'], "+");
    if name.contains('(') {
        name = name
            .strip_suffix(')')
            .unwrap_or(&name)
            .replace(")(", "_")
            .replace(['(', ')'], "_");
    }
    let len = name.encode_utf16().count();
    if len as f64 > max || (!name.starts_with("file+") && name != name.to_lowercase()) {
        let hash = sha256_text(&name);
        // JS slice clamps the end and counts from the end for a negative index.
        let end = (max - 33.0).trunc();
        let limit = if end < 0.0 {
            len.saturating_sub((-end) as usize)
        } else {
            end as usize
        };
        let prefix: Vec<_> = name.encode_utf16().take(limit).collect();
        return format!("{}_{}", String::from_utf16_lossy(&prefix), &hash[..32]);
    }
    name
}

impl<'a> Pnpm<'a> {
    fn isolated(
        install: &Install<'a>,
        lock: Lock,
        snapshot_order: Vec<String>,
        layout: &Value,
    ) -> Self {
        let max = match layout["virtualStoreDirMaxLength"] {
            Value::Int(n) => n as f64,
            Value::Real(n) => n,
            _ => 120.0,
        };
        let mut folders = HashMap::new();
        let mut snapshot_of = HashMap::new();
        // The last distinct snapshot naming a folder wins, as in JS Map
        // insertion order. Do not iterate the unordered lookup table here.
        for id in snapshot_order {
            let folder = folder_name(&id, max);
            snapshot_of.insert(folder.clone(), id.clone());
            folders.insert(id, folder);
        }
        let skipped = layout["skipped"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        let mut public = Edges::new();
        let mut private = Edges::new();
        if let Some(hoisted) = layout["hoistedDependencies"].as_object() {
            for (id, aliases) in hoisted.iter() {
                let (Some(id), Some(aliases)) = (id.as_str(), aliases.as_object()) else {
                    continue;
                };
                for (alias, kind) in aliases.iter() {
                    let Some(alias) = alias.as_str() else {
                        continue;
                    };
                    let map = match kind.as_str() {
                        Some("public") => &mut public,
                        Some("private") => &mut private,
                        _ => continue,
                    };
                    map.insert(alias.into(), id.into());
                }
            }
        }
        Self {
            install: install.clone(),
            lock: Rc::new(lock),
            folders: Rc::new(folders),
            snapshot_of: Rc::new(snapshot_of),
            skipped: Rc::new(skipped),
            public: Rc::new(public),
            private: Rc::new(private),
            scans: Scans::default(),
            closures: HashMap::new(),
            copied: Copied::default(),
        }
    }

    fn roots(&self) -> Vec<JsString> {
        let mut roots = vec!["node_modules".into(), format!("{STORE}/node_modules")];
        roots.extend(self.lock.importers.keys().map(|name| modules(name)));
        for (name, kind) in self
            .install
            .source
            .entries(&self.install.path(STORE))
            .unwrap_or_default()
        {
            if kind == EntryKind::Directory && name != "node_modules" {
                roots.push(format!("{STORE}/{name}/node_modules"));
            }
        }
        sorted_unique(roots)
            .into_iter()
            .map(JsString::from)
            .collect()
    }

    fn stale(&self) -> io::Result<Option<JsString>> {
        let mut stale = Stale::default();
        let lock_time = self.install.mtime(PNPM)?;
        let modified = |path: &str| self.install.source.modified(&self.install.path(path));
        for (id, folder) in self.folders.iter() {
            if self.skipped.contains(id) {
                continue;
            }
            let dir = format!("{STORE}/{folder}/node_modules");
            let path = format!("{dir}/{}", name_of(id));
            match modified(&path)? {
                None => stale.missing.push(path.into()),
                Some(t) if t > lock_time => stale.newer.push(path.into()),
                _ => (),
            }
            for (name, reference) in &self.lock.snapshots[id] {
                let path = format!("{dir}/{name}");
                self.expect(
                    &mut stale,
                    &path,
                    &child(name, reference),
                    modified(&path)?.is_some(),
                );
            }
        }
        for (name, id) in self.private.iter() {
            let path = format!("{STORE}/node_modules/{name}");
            self.expect(&mut stale, &path, id, modified(&path)?.is_some());
        }
        for (importer, declared) in &self.lock.importers {
            self.check_importer(&mut stale, lock_time, importer, declared)?;
        }
        Ok(stale.reason())
    }

    fn check_importer(
        &self,
        stale: &mut Stale,
        lock_time: f64,
        importer: &str,
        declared: &Edges,
    ) -> io::Result<()> {
        let dir = modules(importer);
        let mut links: Edges = declared
            .iter()
            .map(|(name, r)| (name.clone(), child(name, r)))
            .collect();
        if importer == "." {
            for (alias, id) in self.public.iter() {
                if links
                    .get(alias)
                    .is_none_or(|own| self.skipped.contains(own))
                {
                    links.insert(alias.clone(), id.clone());
                }
            }
        }
        let present: HashSet<_> = names(&self.install, &dir, true)?
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        for name in &present {
            let path = format!("{dir}/{name}");
            if !links.contains_key(name) {
                stale.unlisted.push(path.into());
            } else if self.install.mtime(&path)? > lock_time {
                stale.newer.push(path.into());
            }
        }
        for (name, id) in links {
            self.expect(
                stale,
                &format!("{dir}/{name}"),
                &id,
                present.contains(&name),
            );
        }
        Ok(())
    }

    fn expect(&self, stale: &mut Stale, path: &str, target: &str, present: bool) {
        match (self.skipped.contains(target), present) {
            (true, true) => stale.skipped.push(path.into()),
            (false, false) => stale.missing.push(path.into()),
            _ => (),
        }
    }
}
