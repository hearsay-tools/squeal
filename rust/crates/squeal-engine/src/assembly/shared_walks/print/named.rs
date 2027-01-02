//! Every path that the text of a module can mean (032-1413).
//!
//! A walk says where an import led, and that can be far from what it names:
//! `../rates` is a folder whose manifest leads to `lib/defaults.mjs`. A new
//! `rates.mjs` beside the folder takes this import over, and is not near any path
//! of the walk. So the print asks for the names near each path that an import can
//! mean, by all rules at once that were read in Vite 8.4.0: rather more than it
//! takes than less.
//!
//! Where that cannot be told, the walk is not sure: a template text, a source that
//! does not parse, an alias by an expression, a path out of the worktree.
//! Not here: a computed name (`import(name)`), as no walk has what it loads.
use super::{
    Ask, Asks, Decided, Path, Rc, Rules, Tree, Undecided, Value, fs, joined, last, parent, there,
    under,
};
use squeal_graph::js::{SpecifierKind, parse_module};

const SCRIPTS: [&str; 8] = ["js", "mjs", "cjs", "jsx", "ts", "mts", "cts", "tsx"];
const STYLES: [&str; 8] = [
    "css", "scss", "sass", "less", "styl", "stylus", "pcss", "postcss",
];
/// With these a style can name a file.
const IN_STYLES: [&str; 10] = [
    "@import",
    "@use",
    "@forward",
    "@require",
    "@plugin",
    "@config",
    "@reference",
    "@source",
    "@value",
    "composes",
];

/// The imports in the text of this file. None: this cannot tell.
pub(super) fn of(path: &str, bytes: Vec<u8>) -> Option<Vec<String>> {
    let name = last(path).to_lowercase();
    let ending = name.rsplit_once('.').map_or("", |(_, ending)| ending);
    let script = SCRIPTS.contains(&ending);
    let Ok(text) = String::from_utf8(bytes) else {
        return (!script).then(Vec::new);
    };
    if ending == "json" {
        return Some(vec![]);
    }
    if STYLES.contains(&ending) {
        return (!IN_STYLES.iter().any(|word| text.contains(word))).then(Vec::new);
    }
    let module = parse_module(&text, path);
    // Vite reads any other file as a script too. One that is none has no imports.
    if script && module.broken {
        return None;
    }
    let mut names = vec![];
    for s in module.specifiers {
        if s.kind == SpecifierKind::Glob {
            return None;
        }
        names.push(s.specifier);
    }
    names.sort_unstable();
    names.dedup();
    Some(names)
}

/// Every text in it.
fn leaves(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(text) => out.push(text.to_string_lossy().into_owned()),
        Value::Array(list) => list.iter().for_each(|v| leaves(v, out)),
        Value::Object(fields) => fields.iter().for_each(|(_, v)| leaves(v, out)),
        _ => {}
    }
}

/// What the `exports` or `imports` of a manifest give for this key, under any
/// condition.
fn mapped(map: &Value, key: &str) -> Decided<Vec<String>> {
    let mut out = vec![];
    for (pattern, to) in map.as_object().into_iter().flat_map(|all| all.iter()) {
        let pattern = pattern.to_string_lossy();
        let part = match pattern.split_once('*') {
            None if pattern == key => "",
            // The old way to name a whole folder.
            None if pattern.ends_with('/') && key.starts_with(&*pattern) => return Err(Undecided),
            None => continue,
            Some((start, end)) => {
                let part = key.strip_prefix(start).and_then(|k| k.strip_suffix(end));
                let Some(part) = part else { continue };
                part
            }
        };
        let mut found = vec![];
        leaves(to, &mut found);
        out.extend(found.into_iter().map(|t| t.replace('*', part)));
    }
    Ok(out)
}

/// An import with and without what can be a query.
fn readings(import: &str) -> impl Iterator<Item = &str> {
    let cut = |end| import.split_once(end).map(|(path, _)| path);
    [Some(import), cut('?'), cut('#')]
        .into_iter()
        .flatten()
        .filter(|path| !path.is_empty())
}

impl Tree {
    /// The questions for what this module names. Its bytes were asked for before.
    pub(super) fn named(&mut self, rules: &Rules<'_>, module: &str) -> Asks {
        let known = self
            .named
            .get(rules.project)
            .and_then(|all| all.get(module));
        if let Some(known) = known {
            return known.clone();
        }
        let asks = self.asks_of(rules, module);
        let all = self.named.entry(rules.project.to_owned()).or_default();
        all.insert(module.to_owned(), asks.clone());
        asks
    }

    fn asks_of(&mut self, rules: &Rules<'_>, module: &str) -> Asks {
        let names = self
            .imports
            .get(module)
            .cloned()
            .flatten()
            .ok_or(Undecided)?;
        let (dir, mut next) = (parent(module), vec![]);
        for import in names.iter().flat_map(|name| readings(name)) {
            for to in rules.aliases.lead(import).ok_or(Undecided)? {
                // From the root, or as if the module had it in its text.
                if joined("", &under(&to, "x")).is_some() {
                    self.place("", &to, &mut next)?;
                }
                self.import(rules, dir, &to, &mut next)?;
            }
            self.import(rules, dir, import, &mut next)?;
        }
        next.sort_unstable();
        next.dedup();
        Ok(next.into())
    }

    /// All that this text can mean in a module of `dir`.
    fn import(
        &mut self,
        rules: &Rules<'_>,
        dir: &str,
        import: &str,
        next: &mut Vec<u32>,
    ) -> Decided<()> {
        if import.contains(['%', '\\', '\0']) {
            return Err(Undecided);
        }
        if matches!(import, "." | "..") || import.starts_with("./") || import.starts_with("../") {
            return self.place(dir, import, next);
        }
        if let Some(path) = import.strip_prefix('/') {
            let own = self
                .root
                .to_str()
                .and_then(|root| import.strip_prefix(root));
            if let Some(own) = own.filter(|own| own.starts_with('/')) {
                return self.place("", own, next);
            }
            // It begins at the root of the project, or is a place of this machine.
            let first = path.split('/').next().unwrap_or_default();
            if first.is_empty()
                || there(fs::symlink_metadata(Path::new("/").join(first)))?.is_some()
            {
                return Err(Undecided);
            }
            return self.place(rules.folder, path, next);
        }
        if import.starts_with('#') {
            return self.subpath(dir, import, next);
        }
        match import.split_once(':') {
            Some(("node" | "data" | "http" | "https" | "virtual", _)) => Ok(()),
            Some(_) => Err(Undecided),
            None => self.member(dir, import, next),
        }
    }

    /// A path, whether something is there or not.
    fn place(&mut self, dir: &str, path: &str, next: &mut Vec<u32>) -> Decided<()> {
        let Some(to) = joined(dir, path) else {
            // The root itself, or a place outside of it.
            if joined(dir, &under(path, "x")).as_deref() != Some("x") {
                return Err(Undecided);
            }
            for name in ["package.json", "index"] {
                next.push(self.id(Ask::Near(name.to_owned())));
            }
            return Ok(());
        };
        if let Some(real) = self.real(&to)? {
            next.push(self.id(Ask::Near(real)));
        }
        next.push(self.id(Ask::Near(to)));
        Ok(())
    }

    /// Where this path is, if it goes through a link: a manifest there names its
    /// files from there. Undecided: outside of the worktree.
    pub(super) fn real(&self, path: &str) -> Decided<Option<String>> {
        let below = |link: &String| {
            let rest = path.strip_prefix(&**link);
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        };
        if !self.links.iter().any(below) && !path.split('/').any(|part| part == "node_modules") {
            return Ok(None);
        }
        let real = match there(fs::canonicalize(self.at(path)))? {
            Some(real) => real,
            None => match there(fs::canonicalize(self.at(parent(path))))? {
                Some(dir) => dir.join(last(path)),
                None => return Ok(None),
            },
        };
        let real = self.inside(&real)?;
        Ok(Some(real).filter(|real| real != path && !real.is_empty()))
    }

    fn inside(&self, real: &Path) -> Decided<String> {
        let own = real.strip_prefix(&self.root).ok().and_then(Path::to_str);
        own.map(str::to_owned).ok_or(Undecided)
    }

    fn manifest(&mut self, dir: &str) -> Decided<Option<Rc<Value>>> {
        if let Some(known) = self.manifests.get(dir) {
            return Ok(known.clone());
        }
        let text = there(fs::read_to_string(self.at(&under(dir, "package.json"))))?;
        let json = match text {
            Some(text) => Some(Rc::new(squeal_json::parse(&text).map_err(|_| Undecided)?)),
            None => None,
        };
        self.manifests.insert(dir.to_owned(), json.clone());
        Ok(json)
    }

    /// The nearest manifest, and the folder that has it.
    fn own(&mut self, dir: &str) -> Decided<Option<(String, Rc<Value>)>> {
        let mut at = dir;
        loop {
            if let Some(json) = self.manifest(at)? {
                return Ok(Some((at.to_owned(), json)));
            }
            if at.is_empty() {
                return Ok(None);
            }
            at = parent(at);
        }
    }

    /// `#name`, by the nearest manifest. Any nearer one is in the print as soon as
    /// it comes: the print has the manifests of each folder above a path.
    fn subpath(&mut self, dir: &str, import: &str, next: &mut Vec<u32>) -> Decided<()> {
        let Some((at, json)) = self.own(dir)? else {
            return Ok(());
        };
        for to in mapped(&json["imports"], import)? {
            if to.starts_with('.') {
                self.place(&at, &to, next)?;
            } else if to.starts_with(['#', '/']) || to.contains(':') {
                return Err(Undecided);
            } else {
                self.member(&at, &to, next)?;
            }
        }
        Ok(())
    }

    /// A package, if it is a folder of the worktree: by a link, or the one that the
    /// module is in. The lockfile tells of any other.
    fn member(&mut self, dir: &str, import: &str, next: &mut Vec<u32>) -> Decided<()> {
        let words = if import.starts_with('@') { 2 } else { 1 };
        let end = import.match_indices('/').nth(words - 1);
        let (name, rest) = end.map_or((import, ""), |(at, _)| (&import[..at], &import[at + 1..]));
        let mut folders = vec![];
        if let Some((at, json)) = self.own(dir)?
            && json["name"].as_str() == Some(name)
        {
            folders.push(at);
        }
        folders.extend(self.linked(dir, name)?);
        for folder in folders {
            next.push(self.id(Ask::Near(under(&folder, "package.json"))));
            self.place(&folder, ".", next)?;
            if rest.is_empty() {
                continue;
            }
            self.place(&folder, rest, next)?;
            if let Some(json) = self.manifest(&folder)? {
                for to in mapped(&json["exports"], &format!("./{rest}"))? {
                    self.place(&folder, &to, next)?;
                }
            }
        }
        Ok(())
    }

    /// The folder of the worktree that `node_modules` has under this name.
    fn linked(&mut self, dir: &str, name: &str) -> Decided<Option<String>> {
        let known = (dir.to_owned(), name.to_owned());
        if let Some(folder) = self.members.get(&known) {
            return Ok(folder.clone());
        }
        let at = self.at(&under(&under(dir, "node_modules"), name));
        let folder = match there(fs::canonicalize(at))? {
            Some(real) => match real.strip_prefix(&self.root).ok().and_then(Path::to_str) {
                Some(own) if !own.split('/').any(|part| part == "node_modules") => {
                    Some(own.to_owned())
                }
                // Installed, or of another place, which makes no list of ours.
                _ => None,
            },
            None if dir.is_empty() => None,
            None => self.linked(parent(dir), name)?,
        };
        self.members.insert(known, folder.clone());
        Ok(folder)
    }
}

#[cfg(test)]
mod tests;
