//! npm's hidden lockfile: trust every folder or fall back to all of them.
use super::copied::Copied;
use super::folders::{Stale, fingerprint, folders};
use super::scans::Scans;
use super::segments::{Graph, Ids, PackageImport, absent};
use super::{Install, NPM, Reading, ancestors, under};
use squeal_json::{JsString, Object, Value, parse, quote_js, to_string};
use std::collections::{HashMap, HashSet};
use std::io;
use std::rc::Rc;

fn inside(path: &str) -> bool {
    !matches!(path, "" | "..") && !path.starts_with('/') && !path.starts_with("../")
}

fn installed(path: &str) -> bool {
    path.starts_with("node_modules/") || path.contains("/node_modules/")
}

pub(super) fn read<'a>(install: &Install<'a>, text: &str) -> io::Result<(Reading<'a>, Copied)> {
    let parsed = parse(text).ok();
    let empty = Object::new();
    let lock = parsed.as_ref().and_then(Value::as_object).unwrap_or(&empty);
    let packages = lock.get("packages").and_then(Value::as_object);
    let listed: HashSet<_> = packages
        .unwrap_or(&empty)
        .iter()
        .map(|(key, _)| key.clone())
        .collect();
    let mut copied = copied(install, packages.unwrap_or(&empty))?;
    let mut roots = vec![JsString::from("node_modules")];
    for key in &listed {
        let path = key.to_string_lossy();
        if inside(&path) && !installed(&path) {
            let mut modules = key.clone();
            modules.push_str("/node_modules");
            roots.push(modules);
        }
    }
    let folders = folders(install, roots, false)?;
    let reason = if parsed.is_none() {
        Some("not valid JSON".into())
    } else {
        let lock_time = install.mtime(NPM)?;
        let mut stale = Stale::default();
        let mut unseen = listed;
        for folder in &folders {
            let time = install.mtime(&folder.path.to_string_lossy())?;
            if !unseen.remove(&folder.path) {
                stale.unlisted.push(folder.path.clone());
            } else if time > lock_time {
                stale.newer.push(folder.path.clone());
            }
        }
        stale.missing = unseen
            .into_iter()
            .filter(|key| {
                let path = key.to_string_lossy();
                inside(&path) && installed(&path)
            })
            .collect();
        stale.reason()
    };
    for folder in folders.iter().filter(|f| f.link) {
        // As `resolve` names it. A link made by hand is not listed.
        let path = folder.path.to_string_lossy();
        let entry = packages.and_then(|p| p.get(&path));
        let id = entry.and_then(|e| e["resolved"].as_str()).unwrap_or(&path);
        install.link(&mut copied, id, &path)?;
    }
    if let Some(reason) = reason {
        let stale = Reading::Stale {
            manager: "npm",
            reason,
            folders: fingerprint(install, "squeal-package-folders/1", folders)?,
        };
        return Ok((stale, copied));
    }
    let graph = packages.map(|entries| {
        Box::new(Npm {
            install: install.clone(),
            entries: Rc::new(
                entries
                    .iter()
                    .filter(|(_, v)| v.as_object().is_some())
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect(),
            ),
            scans: Scans::default(),
            closures: HashMap::new(),
            copied: copied.clone(),
        }) as Box<dyn Graph>
    });
    let reading = Reading::Normalized(without_own_versions(lock), graph);
    Ok((reading, copied))
}

/// The packages that `--install-links` copied from a folder, and what these
/// bundle. An integrity describes everything else that npm installs, or a
/// commit in its address.
fn copied(install: &Install, packages: &Object) -> io::Result<Copied> {
    let mut copied = Copied::default();
    for (key, package) in packages.iter() {
        let path = key.to_string_lossy();
        if !installed(&path) || package["link"].as_bool() == Some(true) {
            continue;
        }
        // The package that brought this one.
        let (mut at, mut owner) = (&*path, package);
        while owner["inBundle"].as_bool() == Some(true)
            && let Some((outer, _)) = at.rsplit_once("/node_modules/")
            && let Some(entry) = packages.get(outer)
        {
            (at, owner) = (outer, entry);
        }
        let address = owner["resolved"].as_str();
        if owner["integrity"].is_null() && address.is_some_and(|a| a.starts_with("file:")) {
            copied.add(install, &path, &path)?;
        }
    }
    Ok(copied)
}

// Keep JSON.parse property order, even for the packages key. Emit the map
// directly to avoid reinserting thousands of unique keys into a linear Object.
fn without_own_versions(lock: &Object) -> String {
    let mut fields = vec![];
    for (key, value) in lock.iter() {
        if key == "name" || key == "version" {
            continue;
        }
        let encoded = if key == "packages"
            && let Value::Object(packages) = value
        {
            let mut rows = vec![];
            for (path, entry) in packages.iter() {
                let location = path.to_string_lossy();
                let own = location.is_empty() || (inside(&location) && !installed(&location));
                let encoded = if own && let Value::Object(fields) = entry {
                    let kept: Object = fields
                        .iter()
                        .filter(|(k, _)| *k != "version")
                        .map(|(k, v)| (k, v.clone()))
                        .collect();
                    to_string(&Value::Object(kept))
                } else {
                    to_string(entry)
                };
                rows.push(format!("{}:{encoded}", quote_js(path)));
            }
            format!("{{{}}}", rows.join(","))
        } else {
            to_string(value)
        };
        fields.push(format!("{}:{encoded}", quote_js(key)));
    }
    format!("{{{}}}", fields.join(","))
}

#[derive(Clone)]
struct Npm<'a> {
    install: Install<'a>,
    entries: Rc<HashMap<JsString, Value>>,
    scans: Scans,
    closures: HashMap<JsString, Ids>,
    copied: Copied,
}

fn identity(location: &JsString, entry: &Value, copied: &Copied) -> JsString {
    let mut id = location.clone();
    id.push_str("@");
    if let Some(version) = entry["version"].as_js_str() {
        id.push_js(version);
    }
    id.push_str("#");
    let integrity = if entry["integrity"].is_null() {
        &entry["resolved"]
    } else {
        &entry["integrity"]
    };
    if let Some(text) = integrity.as_js_str() {
        id.push_js(text);
    }
    if let Some(files) = location.as_str().and_then(|at| copied.get(at)) {
        id.push_str("#");
        id.push_str(files);
    }
    id
}

impl Npm<'_> {
    fn resolve(&self, from: &str, name: &JsString) -> Option<JsString> {
        for dir in ancestors(from).filter(|dir| !dir.ends_with("node_modules")) {
            let mut location = JsString::from(under(dir, "node_modules/"));
            location.push_js(name);
            if let Some(entry) = self.entries.get(&location) {
                if entry["link"].as_bool() == Some(true)
                    && let Some(target) = entry["resolved"].as_js_str()
                {
                    return Some(target.clone());
                }
                return Some(location);
            }
        }
        None
    }

    fn closure(&mut self, start: JsString) -> &Ids {
        if self.closures.contains_key(&start) {
            return &self.closures[&start];
        }
        let mut found = Ids::new();
        let mut seen = HashSet::new();
        let mut stack = vec![start.clone()];
        while let Some(location) = stack.pop() {
            if !seen.insert(location.clone()) {
                continue;
            }
            let path = location.to_string_lossy();
            let Some(entry) = self.entries.get(&location).filter(|_| installed(&path)) else {
                let mut marker = JsString::from("workspace:");
                marker.push_js(&location);
                if let Some(files) = self.copied.get(&path) {
                    marker.push_str("#");
                    marker.push_str(files);
                }
                found.insert(marker);
                continue;
            };
            if self.scans.types_only(&self.install, &path) {
                let mut marker = location.clone();
                marker.push_str("@types-only");
                found.insert(marker);
                continue;
            }
            let id = identity(&location, entry, &self.copied);
            self.scans.runtime(&id, path.to_string());
            found.insert(id);
            for field in ["dependencies", "optionalDependencies", "peerDependencies"] {
                let Some(names) = entry[field].as_object() else {
                    continue;
                };
                for (name, _) in names.iter() {
                    if let Some(target) = self.resolve(&path, name) {
                        stack.push(target);
                    } else {
                        found.insert(absent(&path, name));
                    }
                }
            }
        }
        self.closures.entry(start).or_insert(found)
    }
}

impl Graph for Npm<'_> {
    fn fresh(&self) -> Box<dyn Graph + '_> {
        Box::new(self.clone())
    }

    fn identities(&mut self, imports: &[PackageImport]) -> Ids {
        let mut found = Ids::new();
        for entry in imports {
            let local = self.install.local(&entry.from);
            let Some(location) = local.and_then(|from| self.resolve(from, &entry.name)) else {
                found.insert(absent(local.unwrap_or(&entry.from), &entry.name));
                continue;
            };
            if entry.manifest
                && installed(&location.to_string_lossy())
                && let Some(record) = self.entries.get(&location)
            {
                found.insert(identity(&location, record, &self.copied));
            } else {
                found.extend(self.closure(location).iter().cloned());
            }
        }
        found
    }

    fn opaque(&mut self, identity: &JsString) -> bool {
        self.scans.opaque(&self.install, identity)
    }
}
