//! The graph retains one copy of each worktree-relative path. Search locations
//! may be external; only internal paths become graph ids.
use super::PytestGraphOptions;
use squeal_keys::js::sort_utf16;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

pub(super) type Id = u32;

pub(super) struct Paths {
    root: PathBuf,
    env: Option<PathBuf>,
    ids: HashMap<Arc<str>, Id>,
    paths: Vec<Arc<str>>,
}
impl Paths {
    pub fn new(opts: &PytestGraphOptions) -> Self {
        Self {
            root: opts.root.clone(),
            env: opts.env.clone(),
            ids: HashMap::new(),
            paths: vec![],
        }
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn inside(&self, path: &Path) -> bool {
        path.strip_prefix(&self.root).is_ok_and(|rel| {
            !rel.as_os_str().is_empty()
                && !rel
                    .iter()
                    .any(|p| p.to_string_lossy().starts_with(".venv") || p == "..")
        }) && !self.env.as_ref().is_some_and(|env| path.starts_with(env))
    }
    pub fn intern(&mut self, path: &Path) -> Option<Id> {
        if !self.inside(path) {
            return None;
        }
        let rel = path.strip_prefix(&self.root).ok()?.to_str()?;
        if let Some(id) = self.find(rel) {
            return Some(id);
        }
        let id = Id::try_from(self.paths.len()).expect("worktree path table exceeds u32");
        let text = Arc::<str>::from(rel);
        self.ids.insert(text.clone(), id);
        self.paths.push(text);
        Some(id)
    }
    pub fn find(&self, rel: &str) -> Option<Id> {
        self.ids.get(rel).copied()
    }
    pub fn rel(&self, id: Id) -> &str {
        &self.paths[id as usize]
    }
    pub fn abs(&self, id: Id) -> PathBuf {
        self.root.join(self.rel(id))
    }
    pub fn sorted(&self, ids: impl IntoIterator<Item = Id>) -> Vec<String> {
        let mut paths: Vec<_> = ids.into_iter().map(|id| self.rel(id).into()).collect();
        sort_utf16(&mut paths);
        paths
    }
}
