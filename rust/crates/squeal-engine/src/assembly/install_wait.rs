//! 001 D5, 032-1172. An ancestor's packages are never this checkout's install.
//! Decide before discovery, independently of where tests would run.
use super::*;
use squeal_keys::packages::LOCKFILES;
use std::{collections::BTreeSet, fs, os::unix::fs::MetadataExt};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MissingInstall {
    pub workspaces: Vec<String>,
    pub command: String,
}

pub(super) type Stamp = (u64, i64, i64, u64);
pub(super) fn stamp(p: &Path) -> Option<Stamp> {
    fs::metadata(p)
        .ok()
        .map(|m| (m.ino(), m.ctime(), m.ctime_nsec(), m.len()))
}

fn has_packages(dir: &Path) -> Option<bool> {
    let mut entries = fs::read_dir(dir).ok()?;
    Some(entries.any(|e| e.is_ok_and(|e| !e.file_name().as_encoded_bytes().starts_with(b"."))))
}

#[derive(Default)]
pub(super) struct Gate {
    paths: Vec<(PathBuf, Option<Stamp>)>,
    // npm ci can empty the directory in place. A previously populated
    // install is not back when only .vite and the hidden lock remain.
    // A fresh lock may legitimately install no optional packages.
    populated: BTreeMap<PathBuf, Stamp>,
    missing: Option<MissingInstall>,
    workspace_install: bool,
    pub next: u64,
    pub changed: bool,
}

impl Gate {
    fn track(&mut self, p: PathBuf) {
        self.paths.push((p.clone(), stamp(&p)));
    }
    pub fn moved(&mut self) -> bool {
        self.paths.iter_mut().any(|(p, old)| {
            let now = stamp(p);
            // Vite can create .vite during the run. Only gaining or losing
            // packages moves this gate; ordinary changes have their key fences.
            if now != *old
                && p.ends_with("node_modules")
                && has_packages(p) == Some(self.populated.contains_key(p))
            {
                *old = now;
            }
            now != *old
        })
    }
    fn manifest(&mut self, dir: &Path) -> io::Result<Value> {
        let path = dir.join("package.json");
        self.track(path.clone());
        match fs::read(&path) {
            Ok(bytes) => {
                Ok(squeal_json::parse(&String::from_utf8_lossy(&bytes)).unwrap_or(Value::Null))
            }
            Err(e) if absent(&e) => Ok(Value::Null),
            Err(e) => Err(io::Error::new(e.kind(), format!("{}: {e}", path.display()))),
        }
    }
    fn installed(&mut self, dir: &Path) -> bool {
        let Some(&(name, _)) = LOCKFILES.iter().find(|(p, _)| dir.join(p).is_file()) else {
            return false;
        };
        let path = dir.join(name);
        let Some(lock) = stamp(&path) else {
            return false;
        };
        self.paths.push((path, Some(lock)));
        if matches!(name, ".pnp.cjs" | ".pnp.js") {
            let state = dir.join(".yarn/install-state.gz");
            self.track(state.clone());
            return state.exists();
        }
        if name.starts_with(".rush/") {
            return true;
        }
        let modules = dir.join("node_modules");
        self.track(modules.clone());
        match has_packages(&modules) {
            None => false,
            Some(true) => {
                self.populated.insert(modules, lock);
                true
            }
            Some(false) if self.populated.get(&modules) == Some(&lock) => false,
            Some(false) => {
                self.populated.remove(&modules);
                true
            }
        }
    }
    fn read(&mut self, root: &Path) -> io::Result<Option<MissingInstall>> {
        self.paths.clear();
        self.workspace_install = false;
        let manifest = self.manifest(root)?;
        let ws = &manifest["workspaces"];
        let patterns: Vec<_> = ws
            .get("packages")
            .unwrap_or(ws)
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        if !declares(&manifest) && patterns.is_empty() || self.installed(root) {
            return Ok(None);
        }
        self.workspace_install = true;
        let mut dirs = BTreeSet::new();
        for exclude in [false, true] {
            for pattern in patterns.iter().filter(|s| s.starts_with('!') == exclude) {
                let parts: Vec<_> = pattern
                    .strip_prefix('!')
                    .unwrap_or(pattern)
                    .split('/')
                    .filter(|s| !matches!(*s, "" | "."))
                    .collect();
                expand(root, &parts, 4, &mut |path| {
                    if exclude {
                        dirs.remove(path);
                    } else {
                        dirs.insert(path.to_owned());
                    }
                })?;
            }
        }
        let mut any = false;
        let mut missing = vec![];
        for dir in dirs {
            if dir != root && declares(&self.manifest(&dir)?) {
                if self.installed(&dir) {
                    any = true;
                } else {
                    missing.push(text(dir.strip_prefix(root).unwrap())?.to_owned());
                }
            }
        }
        if any && missing.is_empty() {
            return Ok(None);
        }
        Ok(Some(MissingInstall {
            workspaces: if any { missing } else { vec![] },
            command: squeal_remote::tree_install::install_command(root, &manifest)?,
        }))
    }
}

fn absent(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

fn declares(v: &Value) -> bool {
    ["dependencies", "devDependencies", "optionalDependencies"]
        .iter()
        .any(|k| {
            v[*k].as_object().is_some_and(|o| !o.is_empty())
                || v[*k].as_array().is_some_and(|a| !a.is_empty())
        })
}

// Like scheduler/workspaces.ts: wildcards skip hidden directories, globstars
// descend at most four levels, and exclusions apply after every inclusion.
fn expand(
    dir: &Path,
    parts: &[&str],
    depth: usize,
    emit: &mut impl FnMut(&Path),
) -> io::Result<()> {
    let Some((&name, tail)) = parts.split_first() else {
        emit(dir);
        return Ok(());
    };
    if name == ".." {
        return Ok(());
    }
    if !name.contains(['*', '?']) {
        return expand(&dir.join(name), tail, 4, emit);
    }
    if name == "**" {
        expand(dir, tail, 4, emit)?;
        if depth == 0 {
            return Ok(());
        }
    }
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if absent(&e) => return Ok(()),
        Err(e) => return Err(e),
    };
    // A segment has no input-glob negation, classes or alternatives.
    let glob = format!("./{}", name.replace('[', "[[]").replace('{', "[{]"));
    let pattern = squeal_policy::InputMatcher::new([&glob.into()])
        .map_err(|e| io::Error::other(e.to_string()))?;
    for e in entries {
        let e = e?;
        let file = e.file_name();
        let part = file.to_string_lossy();
        if part.starts_with('.') || part == "node_modules" || !e.file_type()?.is_dir() {
            continue;
        }
        if name == "**" {
            expand(&e.path(), parts, depth - 1, emit)?;
        } else if pattern.matches(&part) {
            expand(&e.path(), tail, 4, emit)?;
        }
    }
    Ok(())
}

impl WorktreeEngine {
    pub fn missing_install(&self) -> Option<&MissingInstall> {
        self.gate.missing.as_ref()
    }
    /// A transition is written with the revision that withdraws the keys.
    pub fn install_changed(&self) -> bool {
        self.gate.changed
    }

    /// Whether `check_install` would find something in a full look. It still does.
    pub(super) fn install_moved(&mut self) -> io::Result<bool> {
        if self.gate.paths.is_empty() || self.gate.missing.is_some() || self.gate.moved() {
            return Ok(true);
        }
        if !self.gate.workspace_install {
            return Ok(false);
        }
        let missing = self.gate.read(self.reg.env.root()).inspect_err(|_| {
            self.gate.paths.clear();
        })?;
        Ok(missing.is_some())
    }
    pub(super) fn check_install(&mut self, full: bool) -> io::Result<()> {
        let first = self.gate.paths.is_empty();
        let moved = !first && self.gate.moved();
        let expand = full && self.gate.workspace_install;
        if !(first || moved || expand || self.gate.missing.is_some()) {
            return Ok(());
        }
        let missing = self.gate.read(self.reg.env.root()).inspect_err(|_| {
            // Never reuse a partial set of stamps after an I/O failure.
            self.gate.paths.clear();
        })?;
        self.gate.changed = first || missing != self.gate.missing;
        if moved || !first && self.gate.changed {
            self.invalidate_hosts();
            self.interrupt_scan();
            self.withdraw_next = true;
        }
        self.gate.next = if missing.is_some() {
            self.now.saturating_add(1000)
        } else {
            u64::MAX
        };
        self.gate.missing = missing;
        if self.gate.missing.is_some() {
            self.withdraw_next |= self.gate.changed;
            self.state = State::Dirty;
            self.problem = None;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
