use squeal_keys::js::sort_utf16;
use std::{collections::HashMap, path::Path, sync::Arc};

pub(super) type Id = u32;

#[derive(Default)]
pub(super) struct Paths {
    names: Vec<Arc<str>>,
    ids: HashMap<Arc<str>, Id>,
}

impl Paths {
    pub fn get(&self, name: &str) -> Option<Id> {
        self.ids.get(name).copied()
    }
    pub fn intern(&mut self, name: &str) -> Id {
        if let Some(id) = self.get(name) {
            return id;
        }
        let id = Id::try_from(self.names.len()).expect("worktree path table exhausted");
        let name: Arc<str> = name.into();
        self.names.push(name.clone());
        self.ids.insert(name, id);
        id
    }
    pub fn at(&mut self, root: &Path, file: &Path) -> Id {
        self.intern(&relative(root, file))
    }
    pub fn name(&self, id: Id) -> &str {
        &self.names[id as usize]
    }
    pub fn sorted(&self, ids: impl IntoIterator<Item = Id>) -> Vec<String> {
        let mut names: Vec<_> = ids.into_iter().map(|id| self.name(id).to_owned()).collect();
        sort_utf16(&mut names);
        names
    }
}

// A path preload can be outside the root. All interned names stay relative.
pub(super) fn relative(root: &Path, file: &Path) -> String {
    for (up, dir) in root.ancestors().enumerate() {
        if let Ok(path) = file.strip_prefix(dir) {
            let rel = path.to_string_lossy();
            if up == 0 {
                return rel.into_owned();
            }
            return format!("{}{rel}", "../".repeat(up))
                .trim_end_matches('/')
                .into();
        }
    }
    file.to_string_lossy().into_owned()
}
