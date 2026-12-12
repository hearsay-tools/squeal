//! pnpm's isolated layout (`pnpm-install.ts`). Only trust a graph when
//! its snapshot folders and every link a lookup walks through agree.
mod graph;
mod lock;

use super::folders::{Stale, fingerprint, folders, names};
use super::scans::Scans;
use super::segments::Ids;
use super::{EntryKind, Install, PNPM, Reading};
use crate::digest::sha256_text;
use crate::js::sorted_unique;
use graph::{child, name_of};
use lock::{Edges, Lock};
use squeal_json::{JsString, Value, parse};
use std::collections::{HashMap, HashSet};
use std::io;

const STORE: &str = "node_modules/.pnpm";

struct Pnpm<'a> {
    install: Install<'a>,
    lock: Lock,
    folders: HashMap<String, String>,
    snapshot_of: HashMap<String, String>,
    skipped: HashSet<String>,
    public: Edges,
    private: Edges,
    scans: Scans,
    closures: HashMap<String, Ids>,
}

pub(super) fn read<'a>(install: &Install<'a>, text: &str) -> io::Result<Reading<'a>> {
    let Some(graph) = Pnpm::isolated(install, text) else {
        return Ok(Reading::Normalized(
            lock::without_linked_specifiers(text),
            None,
        ));
    };
    if let Some(reason) = graph.stale()? {
        let roots = graph.roots();
        let folders = folders(install, roots, true)?;
        return Ok(Reading::Stale {
            manager: "pnpm",
            reason,
            folders: fingerprint(install, "squeal-pnpm-package-folders/1", folders)?,
        });
    }
    Ok(Reading::Normalized(
        lock::without_linked_specifiers(text),
        Some(Box::new(graph)),
    ))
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
    fn isolated(install: &Install<'a>, text: &str) -> Option<Self> {
        let bytes = install
            .source
            .read(&install.path("node_modules/.modules.yaml"))
            .ok()??;
        let layout = parse(&String::from_utf8_lossy(&bytes)).ok()?;
        if layout["nodeLinker"] != "isolated"
            || layout["virtualStoreDir"] != ".pnpm"
            || layout["enableGlobalVirtualStore"].as_bool() == Some(true)
        {
            return None;
        }
        let (lock, snapshot_order) = lock::parse(text)?;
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
        Some(Self {
            install: install.clone(),
            lock,
            folders,
            snapshot_of,
            skipped,
            public,
            private,
            scans: Scans::default(),
            closures: HashMap::new(),
        })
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
        for (id, folder) in &self.folders {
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
        for (name, id) in &self.private {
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
            for (alias, id) in &self.public {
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
