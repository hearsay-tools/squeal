use super::super::{resolve, text};
use squeal_json::Value;
use squeal_keys::js::sorted_unique;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

#[derive(Debug)]
pub struct Observed {
    pub paths: Vec<String>,
    /// A process the test started imported these files.
    pub direct: Vec<String>,
    /// Directories the run made or removed above a reached file.
    pub written: Vec<String>,
    /// Modules from outside the worktree, by their real paths (032-880).
    pub outside: Vec<String>,
}

type Edges<'a> = HashMap<&'a str, Vec<&'a str>>;
#[derive(Default)]
pub(super) struct Graph<'a> {
    children: Edges<'a>,
    spawned: Edges<'a>,
    written: Edges<'a>,
    outside: HashSet<&'a str>,
    /// Those that no test file or conftest loaded, so each file counts them.
    shared: HashSet<&'a str>,
    conftests: HashSet<&'a str>,
    imported: HashSet<&'a str>,
    session: HashSet<&'a str>,
    importers: HashSet<&'a str>,
}
impl<'a> Graph<'a> {
    pub fn add(&mut self, record: &'a Value) {
        let ctx = record["ctx"].as_str();
        let to = record["to"].as_str();
        match record["type"].as_str() {
            Some("written") => {
                if let (Some(ctx), Some(dir)) = (ctx, record["path"].as_str()) {
                    self.written.entry(ctx).or_default().push(dir);
                }
            }
            Some("spawned") => {
                if let (Some(ctx), Some(to)) = (ctx, to) {
                    self.children.entry(ctx).or_default().push(to);
                    self.spawned.entry(ctx).or_default().push(to);
                }
            }
            Some("outside") => {
                if let Some(to) = to {
                    self.outside.insert(to);
                    if let Some(from) = record["from"].as_str().or(ctx) {
                        self.children.entry(from).or_default().push(to);
                    } else {
                        self.shared.insert(to);
                    }
                }
            }
            Some("import") => {
                if let Some(to) = to {
                    self.imported.insert(to);
                    if to.ends_with("/conftest.py") {
                        self.conftests.insert(to);
                    }
                    let importer = record["from"].as_str();
                    self.importers.extend(importer);
                    if let Some(from) = importer.or(ctx) {
                        self.children.entry(from).or_default().push(to);
                    } else {
                        self.session.insert(to);
                    }
                }
            }
            _ => {}
        }
    }
    fn reach(&self, mut todo: Vec<&'a str>) -> HashSet<&'a str> {
        let mut seen = HashSet::new();
        while let Some(node) = todo.pop() {
            if seen.insert(node)
                && let Some(children) = self.children.get(node)
            {
                todo.extend(children);
            }
        }
        seen
    }
    pub fn file(&self, root: &Path, file: &'a str) -> Observed {
        let mut todo = vec![file];
        for &conf in &self.conftests {
            if Path::new(conf)
                .parent()
                .is_some_and(|p| Path::new(file).starts_with(p))
            {
                todo.push(conf);
            }
        }
        let seen = self.reach(todo);
        let outside = self.outside.intersection(&seen).chain(&self.shared);
        let outside = sorted_unique(outside.map(|s| s.to_string()));
        let paths = relative(root, seen);
        let direct = relative(root, self.spawned.get(file).into_iter().flatten().copied());
        let made = relative(root, self.written.get(file).into_iter().flatten().copied());
        let written = made
            .into_iter()
            .filter(|dir| {
                paths
                    .iter()
                    .any(|path| path != dir && Path::new(path).starts_with(dir))
            })
            .collect();
        Observed {
            paths,
            direct,
            written,
            outside,
        }
    }
    pub fn session(&self, root: &Path, files: &[super::BatchFile]) -> Vec<String> {
        let implicit = self
            .importers
            .difference(&self.imported)
            .filter(|&&s| !files.iter().any(|f| f.real == *s));
        let todo = self
            .session
            .iter()
            .chain(implicit)
            .filter(|s| !self.conftests.contains(**s))
            .copied()
            .collect();
        relative(root, self.reach(todo))
    }
}
fn relative<'a>(root: &Path, paths: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    sorted_unique(paths.into_iter().filter_map(|s| {
        if !Path::new(s).is_absolute() {
            return None;
        }
        let path = resolve(root, s);
        let rel = path.strip_prefix(root).ok()?;
        (!rel.as_os_str().is_empty()).then(|| text(rel))
    }))
}
