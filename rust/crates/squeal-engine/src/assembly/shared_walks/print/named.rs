//! The imports that a mark may rest on (032-1413).
//!
//! A mark says that no runner has to be asked again, so nothing may take an import
//! over that the print does not see. A list of all that could do so had holes for
//! each version of Vite. So this is a list of the few kinds of import that are
//! known to the end, as Vite 6.0.0 to 8.4.0 look for them. Whatever else a module
//! has, its runner is asked again:
//! - `./x.js`, a file of this name;
//! - `./x.js` in TypeScript for `x.ts`, or `x.tsx`, where there is no `x.js`;
//! - `./x` for `x` with one of the usual endings, in their order;
//! - `./x` for the index file of a folder without a manifest;
//! - a package by its name, or a module of Node.
//!
//! For each the print has every place that comes before the one that was found,
//! and the runner said that it was led there and nowhere else. A project with an
//! alias, or with other settings than Vite has by itself, has no marks at all
//! (`is_plain`).
use super::{
    Answer, Arc, Ask, Asks, Decided, HashSet, Kind, Path, Rc, Tree, Undecided, Value, changed, fs,
    joined, last, parent, texts, there, under,
};
use crate::assembly::shared_walks::aliases::is_vites_own;
use squeal_graph::js::{SpecifierKind, parse_module};
use squeal_keys::digest::{hex, sha256};
use squeal_wire::runner::FileImports;

/// In the order in which Vite tries them.
const ENDINGS: [&str; 7] = ["mjs", "js", "mts", "ts", "jsx", "tsx", "json"];
const OTHERS: [&str; 2] = ["cjs", "cts"];
/// For one of these in TypeScript, the files that it can be made of.
const MADE: [(&str, &[&str]); 4] = [
    ("js", &["ts", "tsx"]),
    ("mjs", &["mts"]),
    ("cjs", &["cts"]),
    ("jsx", &["tsx"]),
];
/// A package of the same name comes before each, unless it is written `node:fs`.
const NODES: [&str; 42] = [
    "assert",
    "async_hooks",
    "buffer",
    "child_process",
    "cluster",
    "console",
    "constants",
    "crypto",
    "dgram",
    "diagnostics_channel",
    "dns",
    "domain",
    "events",
    "fs",
    "http",
    "http2",
    "https",
    "inspector",
    "module",
    "net",
    "os",
    "path",
    "perf_hooks",
    "process",
    "punycode",
    "querystring",
    "readline",
    "repl",
    "stream",
    "string_decoder",
    "sys",
    "timers",
    "tls",
    "trace_events",
    "tty",
    "url",
    "util",
    "v8",
    "vm",
    "wasi",
    "worker_threads",
    "zlib",
];

/// The settings that lead imports, as they are if a project gives none: read from
/// Vitest 4.1.10 with Vite 6.4.6, 7.3.8 and 8.0.0, and 5.0.3 with 8.4.0. No alias.
pub(in super::super) fn is_plain(settings: &str) -> bool {
    let Ok(Value::Array(parts)) = squeal_json::parse(settings) else {
        return false;
    };
    let is = |v: &Value, list: &[&str]| {
        let all = v.as_array();
        all.is_some_and(|all| {
            all.iter()
                .map(Value::as_str)
                .eq(list.iter().map(|t| Some(*t)))
        })
    };
    let usual = |v: &Value, lists: &[&[&str]]| lists.iter().any(|list| is(v, list));
    let off = |v: &Value| matches!(v, Value::Null | Value::Bool(false));
    const MODE: &str = "development|production";
    let plain = |part: &Value| {
        let endings = [".mjs", ".js", ".mts", ".ts", ".jsx", ".tsx", ".json"];
        is(&part["extensions"], &endings)
            && is(&part["dedupe"], &[])
            && usual(
                &part["mainFields"],
                &[&[], &["module", "jsnext:main", "jsnext"]],
            )
            && usual(
                &part["conditions"],
                &[&["node", MODE], &["module", "node", MODE]],
            )
            && usual(
                &part["externalConditions"],
                &[&["node"], &["node", "module-sync"]],
            )
            && off(&part["preserveSymlinks"])
            && off(&part["tsconfigPaths"])
            && has_no_alias(part)
    };
    let mut all = parts.iter().filter(|p| matches!(p, Value::Object(_)));
    all.clone().next().is_some() && all.all(plain)
}

fn has_no_alias(part: &Value) -> bool {
    let all = part["alias"].as_array();
    all.is_some_and(|all| all.iter().all(is_vites_own))
}

/// An import in the text of a module.
#[derive(Clone)]
pub(super) struct Import {
    name: String,
    /// By Node's own rules, which know fewer endings.
    required: bool,
}

/// The imports of this file. None: it has one that this cannot tell.
pub(super) fn of(path: &str, bytes: Vec<u8>) -> Option<Vec<Import>> {
    let ending = ending(path);
    if ending == "json" {
        return Some(vec![]);
    }
    if !ENDINGS.contains(&ending) && !OTHERS.contains(&ending) {
        return None;
    }
    let text = String::from_utf8(bytes).ok()?;
    let module = parse_module(&text, path);
    if module.broken || module.begun {
        return None;
    }
    let imports = module.specifiers.into_iter().map(|s| match s.kind {
        SpecifierKind::Glob => None,
        kind => Some(Import {
            name: s.specifier,
            required: kind == SpecifierKind::Require,
        }),
    });
    imports.collect()
}

fn ending(path: &str) -> &str {
    let dot = last(path).rsplit_once('.');
    dot.map_or("", |(_, ending)| ending)
}

/// The package that this import names, if it names one by letters alone.
fn package(import: &str) -> Decided<&str> {
    let words = if import.starts_with('@') { 2 } else { 1 };
    let end = import.match_indices('/').nth(words - 1);
    let name = end.map_or(import, |(at, _)| &import[..at]);
    let letter = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~');
    let word = |w: &str| !w.is_empty() && !w.starts_with('.') && w.chars().all(letter);
    let fine = name.strip_prefix('@').unwrap_or(name).split('/').all(word)
        && name.split('/').count() == words
        && !import.contains(['?', '#', '%', '\\', ':', '\0']);
    if fine { Ok(name) } else { Err(Undecided) }
}

impl Tree {
    /// The questions for what this module imports.
    pub(super) fn named(&mut self, module: &Arc<FileImports>) -> Asks {
        let at = Arc::as_ptr(module);
        if let Some((_, known)) = self.named.get(&at) {
            return known.clone();
        }
        let asks = self.asks_of(module).map(Rc::from);
        self.named.insert(at, (module.clone(), asks.clone()));
        asks
    }

    fn asks_of(&mut self, module: &FileImports) -> Decided<Vec<u32>> {
        let (path, dir) = (&*module.path, parent(&module.path));
        if self.is_elsewhere(path) || !self.has(path, &module.sha1) {
            return Err(Undecided);
        }
        let imports = self.imports.get(path).cloned().flatten();
        let own = self.own_name(dir)?;
        let typed = matches!(ending(path), "ts" | "mts" | "cts" | "tsx");
        let (mut next, mut led) = (vec![], HashSet::new());
        for import in imports.ok_or(Undecided)? {
            let name = &*import.name;
            if name.starts_with("./") || name.starts_with("../") {
                let to = self.relative(dir, name)?;
                let found = self.leads(&to, typed, import.required)?;
                next.push(self.id(Ask::Near(to)));
                next.push(self.id(Ask::Near(found.clone())));
                led.insert(found);
            } else if !name.starts_with("node:") {
                let name = package(name)?;
                if own.as_deref() == Some(name) {
                    return Err(Undecided); // It can mean itself.
                }
                next.push(self.id(Ask::Place(dir.to_owned(), name.to_owned())));
            }
        }
        // The runner says the same, or some rule is at work that is not known here.
        let walked = module.static_paths.iter().chain(&module.dynamic);
        if walked.map(|p| &**p).collect::<HashSet<_>>() != led.iter().map(|p| &**p).collect() {
            return Err(Undecided);
        }
        next.sort_unstable();
        next.dedup();
        Ok(next)
    }

    /// Behind a link, of a package, or in a folder that nobody looked into.
    fn is_elsewhere(&self, path: &str) -> bool {
        let below = |link: &String| {
            let rest = path.strip_prefix(&**link);
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        };
        self.links.iter().any(below)
            || self.skipped.iter().any(|dir| path.starts_with(&**dir))
            || path.split('/').any(|part| part == "node_modules")
    }

    /// The path that this names, whether something is there or not.
    fn relative(&self, dir: &str, import: &str) -> Decided<String> {
        // Each part is a name, after those that go up.
        let mut parts = import.split('/').skip_while(|p| matches!(*p, "." | ".."));
        if import.contains(['?', '#', '%', '\\', ':', '\0'])
            || parts.clone().next().is_none()
            || parts.any(|p| matches!(p, "" | "." | ".."))
        {
            return Err(Undecided);
        }
        let to = joined(dir, import).ok_or(Undecided)?;
        if self.is_elsewhere(&to) {
            return Err(Undecided);
        }
        Ok(to)
    }

    /// Where Vite finds it. All that it looks at before has the same stem, or is the
    /// manifest or an index of that folder: `near` has those.
    fn leads(&mut self, to: &str, typed: bool, required: bool) -> Decided<String> {
        let there = self.kind(to)?;
        if there == Some(Kind::File) {
            let known = ENDINGS.contains(&ending(to)) || OTHERS.contains(&ending(to));
            return if known { Ok(to.into()) } else { Err(Undecided) };
        }
        if required {
            return Err(Undecided);
        }
        if typed
            && let Some((bare, end)) = to.rsplit_once('.')
            && let Some((_, made)) = MADE.iter().find(|(made, _)| *made == end)
            && let Some(found) = self.first(bare, made)?
        {
            return Ok(found);
        }
        if let Some(found) = self.first(to, &ENDINGS)? {
            return Ok(found);
        }
        if there != Some(Kind::Folder) || self.kind(&under(to, "package.json"))?.is_some() {
            return Err(Undecided);
        }
        self.first(&under(to, "index"), &ENDINGS)?.ok_or(Undecided)
    }

    fn first(&mut self, bare: &str, endings: &[&str]) -> Decided<Option<String>> {
        for ending in endings {
            let path = format!("{bare}.{ending}");
            match self.kind(&path)? {
                Some(Kind::File) => return Ok(Some(path)),
                Some(_) => return Err(Undecided),
                None => {}
            }
        }
        Ok(None)
    }

    /// What is at this very path. Undecided: a link, or a name that differs only in
    /// its case, which some file systems take for the same.
    fn kind(&mut self, path: &str) -> Decided<Option<Kind>> {
        if path.is_empty() {
            return Ok(Some(Kind::Folder));
        }
        let dir = parent(path);
        if self.kind(dir)? != Some(Kind::Folder) {
            return Ok(None);
        }
        self.names(dir)?;
        let names = &self.names[dir];
        let Some(same) = names.by_name.get(&last(path).to_lowercase()) else {
            return Ok(None);
        };
        match &same[..] {
            [one] if names.all[*one].name == last(path) => match names.all[*one].kind {
                Kind::Link => Err(Undecided),
                kind => Ok(Some(kind)),
            },
            _ => Err(Undecided),
        }
    }

    /// The name in the nearest manifest above a module. Undecided: one that is a link,
    /// or that leads single files elsewhere. The print has the manifests up to the root.
    fn own_name(&mut self, dir: &str) -> Decided<Option<String>> {
        if let Some(known) = self.own_names.get(dir) {
            return known.clone();
        }
        let found = self.find_own_name(dir);
        self.own_names.insert(dir.to_owned(), found.clone());
        found
    }

    fn find_own_name(&mut self, dir: &str) -> Decided<Option<String>> {
        let at = self.at(&under(dir, "package.json"));
        let Some(meta) = there(fs::symlink_metadata(&at))? else {
            return match dir {
                "" => Ok(None),
                _ => self.own_name(parent(dir)),
            };
        };
        let text = fs::read_to_string(at).map_err(|_| Undecided)?;
        let json = squeal_json::parse(&text).map_err(|_| Undecided)?;
        if !meta.is_file() || matches!(json["browser"], Value::Object(_)) {
            return Err(Undecided);
        }
        Ok(json["name"].as_str().map(str::to_owned))
    }

    /// Where this folder finds a package of this name: each `node_modules` up to the
    /// one that has it, and the manifest there. Or nowhere, for a module of Node.
    pub(super) fn place(&self, dir: &str, name: &str) -> Decided<Answer> {
        let mut said = vec!["place".to_owned(), dir.to_owned(), name.to_owned()];
        let (mut up, mut at) = (dir, 0);
        loop {
            let folder = under(&under(up, "node_modules"), name);
            // `node_modules`, and the scope of a name that has one.
            for over in Path::new(&folder).ancestors().skip(1) {
                let Some(over) = over.to_str().filter(|o| o.len() > up.len()) else {
                    break;
                };
                if let Some(meta) = there(fs::symlink_metadata(self.at(over)))? {
                    if !meta.is_dir() {
                        return Err(Undecided);
                    }
                    // At the root a cache comes and goes there too, and the
                    // fingerprint of the installation tells of that one.
                    if !up.is_empty() {
                        at = at.max(changed(&meta));
                    }
                }
            }
            if let Some(meta) = there(fs::symlink_metadata(self.at(&folder)))? {
                let real = fs::canonicalize(self.at(&folder)).map_err(|_| Undecided)?;
                let inside = real.strip_prefix(&self.root).unwrap_or(&real);
                let installed = inside.iter().any(|part| part == "node_modules");
                let manifest = self.at(&folder).join("package.json");
                let plain = there(fs::symlink_metadata(&manifest))?.is_some_and(|m| m.is_file());
                if !installed || !plain {
                    return Err(Undecided);
                }
                let bytes = fs::read(manifest).map_err(|_| Undecided)?;
                let link = meta.is_symlink().then(|| self.link(&folder)).transpose()?;
                said.extend([up.into(), link.unwrap_or_default(), hex(&sha256(&[&bytes]))]);
                at = at.max(changed(&meta));
                break;
            }
            if up.is_empty() {
                let over = |root: &Path| root.join("node_modules").join(name);
                let mut above = self.root.ancestors().skip(1).map(over);
                if !NODES.contains(&name) || above.any(|at| fs::symlink_metadata(at).is_ok()) {
                    return Err(Undecided);
                }
                said.push("of Node".into());
                break;
            }
            up = parent(up);
        }
        Ok(Answer {
            digest: texts(said.iter().map(String::as_str)),
            changed: at,
            next: vec![],
        })
    }
}

#[cfg(test)]
mod tests;
