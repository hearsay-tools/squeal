//! What a tsconfig takes its options from. Its aliases can stand in a file of any
//! name, so each file that it extends decides for every import like itself.
use super::*;
use squeal_wire::runner::Change;
use std::{collections::BTreeSet, fs, path::Component};

impl WorktreeEngine {
    /// The tsconfigs that take their options from a file of any name that moved, or
    /// that may do so: of one that is not understood nobody knows. To a runner the
    /// edit of a base is an edit of each of them (032-614).
    pub(super) fn led_configs(
        &self,
        moved: &[InvalidatedPath],
    ) -> io::Result<Vec<InvalidatedPath>> {
        let other = |c: &&InvalidatedPath| {
            let path = c.path.as_str();
            let known = base(path) == "package.json" || read_by_name(path);
            path.ends_with(".json") && !known && !installed(Path::new(path))
        };
        let moved: Vec<_> = moved.iter().filter(other).collect();
        if moved.is_empty() {
            return Ok(vec![]);
        }
        let mut present = Present::default();
        for id in self.listing.members() {
            let path = String::from_utf8_lossy(self.ledger.paths().require(id)?);
            // Git lists an installation that it does not ignore (032-701).
            if !installed(Path::new(&*path)) {
                present.0.insert(path.into_owned());
            }
        }
        let root = fs::canonicalize(self.listing.root())?;
        let mut led = vec![];
        for config in present.0.iter().filter(|p| read_by_name(p)) {
            let chain = present.chain(&root, config);
            let mut leads = moved
                .iter()
                .filter(|c| chain.as_ref().is_none_or(|chain| chain.contains(&c.path)));
            if let Some(first) = leads.next() {
                let touched = |c: &InvalidatedPath| c.kind == Change::Touch;
                let kind = match touched(first) && leads.all(|c| touched(c)) {
                    true => Change::Touch,
                    false => Change::Change,
                };
                let path = config.clone();
                led.push(InvalidatedPath { path, kind });
            }
        }
        Ok(led)
    }
}

/// The project's own files that git lists.
#[derive(Default)]
struct Present(BTreeSet<String>);

impl Present {
    /// With the config itself. None: a file of the chain is not found or not
    /// understood, so nobody knows what decides here.
    fn chain(&self, root: &Path, config: &str) -> Option<Vec<String>> {
        let (mut pending, mut followed) = (vec![config.to_owned()], Vec::new());
        while let Some(path) = pending.pop() {
            if !followed.contains(&path) {
                let text = fs::read_to_string(root.join(&path)).ok()?;
                self.bases(root, &path, &text, &mut pending)?;
                followed.push(path);
            }
        }
        Some(followed)
    }

    fn bases(&self, root: &Path, path: &str, text: &str, found: &mut Vec<String>) -> Option<()> {
        let json = squeal_json::parse_jsonc(text)?;
        let dir = root.join(path).parent()?.to_owned();
        for extended in list(&json["extends"]) {
            let name = extended.as_str()?;
            if name.starts_with(['.', '/']) {
                found.extend(file(root, &dir.join(name))?);
            } else {
                self.package(root, &dir, name, found)?;
            }
        }
        for reference in list(&json["references"]) {
            found.extend(file(root, &dir.join(reference["path"].as_str()?))?);
        }
        Some(())
    }

    /// The manifest of a package can lead a name to any file in it. Of one that
    /// was installed the first keys tell. All of a package that is developed here
    /// decide.
    fn package(&self, root: &Path, dir: &Path, name: &str, found: &mut Vec<String>) -> Option<()> {
        let parts = if name.starts_with('@') { 2 } else { 1 };
        let name: PathBuf = name.split('/').take(parts).collect();
        let above = dir.ancestors().take_while(|at| at.starts_with(root));
        let mut known = false;
        for at in above.map(|at| at.join("node_modules").join(&name)) {
            if missing(&at) {
                continue;
            }
            known = true;
            if let Some(folder) = here(root, &at)? {
                let files = self.0.iter().filter(|path| {
                    Path::new(path).starts_with(&folder)
                        && path.ends_with(".json")
                        && base(path) != "package.json"
                });
                found.extend(files.cloned());
            }
        }
        known.then_some(())
    }
}

/// A tool finds it by this name. Any other is told to it.
fn read_by_name(path: &str) -> bool {
    let name = base(path);
    name.ends_with(".json") && (name.starts_with("tsconfig") || name.starts_with("jsconfig"))
}
fn base(path: &str) -> &str {
    path.rsplit('/').next().unwrap()
}
fn installed(path: &Path) -> bool {
    path.components()
        .any(|c| c == Component::Normal("node_modules".as_ref()))
}
fn missing(path: &Path) -> bool {
    fs::symlink_metadata(path).is_err_and(|e| {
        let kinds = [io::ErrorKind::NotFound, io::ErrorKind::NotADirectory];
        kinds.contains(&e.kind())
    })
}

fn list(value: &Value) -> &[Value] {
    match value {
        Value::Null => &[],
        Value::Array(items) => items,
        one => std::slice::from_ref(one),
    }
}

/// TypeScript lets the end of the name out. Each that is there may be meant.
fn file(root: &Path, path: &Path) -> Option<Vec<String>> {
    let mut json = path.as_os_str().to_owned();
    json.push(".json");
    let all = [path.to_owned(), json.into(), path.join("tsconfig.json")];
    let all: Vec<_> = all.into_iter().filter(|p| p.is_file()).collect();
    let found = all
        .iter()
        .map(|p| here(root, p))
        .collect::<Option<Vec<_>>>()?;
    (!all.is_empty()).then(|| found.into_iter().flatten().collect())
}

/// Its path in this worktree, or none if it was installed. Outside of it nobody
/// compares anything.
fn here(root: &Path, path: &Path) -> Option<Option<String>> {
    let real = fs::canonicalize(path).ok()?;
    if installed(&real) && installed(path) {
        return Some(None);
    }
    let path = real.strip_prefix(root).ok()?;
    Some(Some(path.to_str()?.to_owned()))
}
