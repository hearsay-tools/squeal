//! Keep JS path identity through interning, comparison and JSON. Only the
//! filesystem probes encode paths as Node does, replacing unpaired surrogates.
use squeal_json::{JsString, Value};
use std::{cell::OnceCell, collections::HashMap, path::PathBuf, rc::Rc};

pub type Id = u32;
#[derive(Default)]
pub struct Paths {
    ids: HashMap<Rc<JsString>, Id>,
    names: Vec<Rc<JsString>>,
    pub root: PathBuf,
    present: Vec<OnceCell<bool>>,
    barrels: Vec<OnceCell<bool>>,
}
impl Paths {
    pub fn id(&mut self, path: &str) -> Id {
        self.intern(&path.into())
    }
    pub fn intern(&mut self, path: &JsString) -> Id {
        if let Some(id) = self.ids.get(path) {
            return *id;
        }
        let id = self.names.len() as Id;
        let name = Rc::new(path.clone());
        self.ids.insert(Rc::clone(&name), id);
        self.names.push(name);
        self.present.push(OnceCell::new());
        self.barrels.push(OnceCell::new());
        id
    }
    pub fn lookup(&self, path: &JsString) -> Option<Id> {
        self.ids.get(path).copied()
    }
    pub fn list(&mut self, v: &Value) -> Vec<Id> {
        crate::items(v)
            .iter()
            .filter_map(Value::as_js_str)
            .map(|p| self.intern(p))
            .collect()
    }
    pub fn name(&self, id: Id) -> &JsString {
        &self.names[id as usize]
    }
    pub fn cmp(&self, a: Id, b: Id) -> std::cmp::Ordering {
        self.name(a).cmp(self.name(b))
    }
    pub fn directory(&self, id: Id) -> bool {
        let name = self.name(id);
        name.as_str().map_or_else(
            || name.units().last() == Some(b'/' as u16),
            |s| s.ends_with('/'),
        )
    }
    pub fn module(&self, id: Id) -> bool {
        let name = self.name(id);
        let extension = |ext: &str| {
            matches!(
                ext,
                "js" | "ts" | "jsx" | "tsx" | "mts" | "cts" | "mjs" | "cjs" | "py"
            )
        };
        if let Some(s) = name.as_str() {
            return s.rsplit_once('.').is_some_and(|(_, ext)| extension(ext));
        }
        let units: Vec<_> = name.units().collect();
        units
            .iter()
            .rposition(|&u| u == b'.' as u16)
            .and_then(|i| String::from_utf16(&units[i + 1..]).ok())
            .is_some_and(|ext| extension(&ext))
    }
    pub fn exists(&self, id: Id) -> bool {
        *self.present[id as usize].get_or_init(|| {
            self.root
                .join(self.name(id).to_string_lossy().as_ref())
                .exists()
        })
    }
    pub fn barrel(&self, id: Id) -> bool {
        *self.barrels[id as usize].get_or_init(|| {
            let name = self.name(id).to_string_lossy();
            std::fs::read_to_string(self.root.join(name.as_ref()))
                .is_ok_and(|s| squeal_graph::barrel::is_barrel(&s, &name))
        })
    }
}
