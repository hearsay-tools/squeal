//! The host's files.json. Keep insertion order across updates and merges,
//! but do not linearly scan the manifest for each incoming file.
use super::{lock::nonce, read_entry};
use crate::{
    package_manager::{read_json, remove},
    tree_wire::{TreeEntry, TreeMode, inside_root},
};
use squeal_json::{JsString, object, quote_js, to_string};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{self, Write},
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
};

#[derive(Default, Clone)]
pub(super) struct Files {
    held: HashMap<JsString, (usize, TreeEntry)>,
    next: usize,
}

impl Files {
    fn set(&mut self, entry: TreeEntry) {
        let index = self.held.get(&entry.path).map(|p| p.0).unwrap_or_else(|| {
            self.next += 1;
            self.next
        });
        self.held.insert(entry.path.clone(), (index, entry));
    }
    pub fn get(&self, key: &JsString) -> Option<&TreeEntry> {
        self.held.get(key).map(|(_, e)| e)
    }
    pub fn paths(&self) -> impl Iterator<Item = &JsString> {
        self.held.keys()
    }

    pub fn load(state: &Path) -> Option<Self> {
        let mut files = Self::default();
        files.merge(state).then_some(files)
    }
    pub fn merge(&mut self, state: &Path) -> bool {
        let record = read_json(&state.join("files.json"));
        let Some(obj) = record.as_object() else {
            return false;
        };
        for (path, v) in obj.iter() {
            let Some(blob) = v["blob"].as_js_str() else {
                continue;
            };
            let mode = match v.get("mode") {
                None => TreeMode::Plain,
                Some(m) if m == &"x" => TreeMode::Executable,
                Some(m) if m == &"link" => TreeMode::Link,
                _ => continue,
            };
            self.set(TreeEntry {
                path: path.clone(),
                blob: blob.clone(),
                mode,
            });
        }
        true
    }
    pub fn reconcile(&mut self, root: &Path, given: &HashSet<JsString>) {
        self.held.retain(|p, (_, e)| {
            given.contains(p) && read_entry(root, p).is_some_and(|(f, _)| f.blob == e.blob)
        });
    }
    fn ordered(&self) -> Vec<&TreeEntry> {
        let mut entries: Vec<_> = self.held.values().collect();
        // Object.keys enumerates canonical array indices before other keys.
        entries.sort_by_cached_key(|(index, e)| {
            let key = e.path.as_str().unwrap_or_default();
            let numeric = key.parse::<u32>().ok().filter(|n| n.to_string() == key);
            (numeric.unwrap_or(u32::MAX), *index)
        });
        entries.into_iter().map(|(_, e)| e).collect()
    }
    pub fn save(&self, state: &Path) -> io::Result<()> {
        let mut data = String::from("{");
        for e in self.ordered() {
            if data.len() > 1 {
                data.push(',')
            }
            data.push_str(&quote_js(&e.path));
            data.push(':');
            let value = match e.mode {
                TreeMode::Plain => object! {"blob"=>&e.blob},
                TreeMode::Executable => object! {"blob"=>&e.blob,"mode"=>"x"},
                TreeMode::Link => object! {"blob"=>&e.blob,"mode"=>"link"},
            };
            data.push_str(&to_string(&value));
        }
        data.push('}');
        replace(&state.join("files.json"), data.as_bytes(), None)
    }
    pub fn remove(&mut self, root: &Path, path: &JsString) -> io::Result<()> {
        if self.get(path).is_none() {
            return Ok(());
        }
        if path.as_str().is_some_and(inside_root) {
            match place(root, path, false) {
                Ok(at) => remove(&at)?,
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                    ) => {}
                Err(e) => return Err(e),
            }
        }
        self.held.remove(path);
        Ok(())
    }
    pub fn remove_omitted(&mut self, root: &Path, given: &HashSet<JsString>) -> io::Result<()> {
        let old: Vec<_> = self
            .ordered()
            .into_iter()
            .filter(|e| !given.contains(&e.path))
            .map(|e| e.path.clone())
            .collect();
        for path in old {
            self.remove(root, &path)?;
        }
        Ok(())
    }
    pub fn write(&mut self, root: &Path, entry: &TreeEntry, bytes: &[u8]) -> io::Result<()> {
        let at = place(root, &entry.path, true)?;
        remove(&at)?;
        match entry.mode {
            TreeMode::Link => symlink(String::from_utf8_lossy(bytes).as_ref(), at)?,
            mode => replace(
                &at,
                bytes,
                Some(if mode == TreeMode::Executable {
                    0o755
                } else {
                    0o644
                }),
            )?,
        }
        self.set(entry.clone());
        Ok(())
    }
}

fn replace(at: &Path, bytes: &[u8], mode: Option<u32>) -> io::Result<()> {
    let next = at.with_file_name(format!(".{}-{}.squeal-part", std::process::id(), nonce()));
    let mut file = fs::File::create_new(&next)?;
    file.write_all(bytes)?;
    if let Some(bits) = mode {
        file.set_permissions(fs::Permissions::from_mode(bits))?;
    }
    drop(file);
    fs::rename(next, at)
}

/// Resolve each parent before creating the next one. This matters when an
/// earlier sync or an exec replaced a directory with a link.
fn place(root: &Path, path: &JsString, create: bool) -> io::Result<PathBuf> {
    let Some(name) = path.as_str().filter(|s| inside_root(s)) else {
        return Err(io::Error::other(format!(
            "runner host: the path {} leaves the root",
            quote_js(path)
        )));
    };
    let real = root.canonicalize()?;
    let mut parent = real.clone();
    let relative = Path::new(name);
    for component in relative.parent().unwrap() {
        parent.push(component);
        if create {
            match fs::create_dir(&parent) {
                Ok(()) => continue,
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
                Err(e) => return Err(e),
            }
        }
        parent = parent.canonicalize()?;
        if !parent.starts_with(&real) {
            return Err(io::Error::other(format!(
                "runner host: the path {name} leads outside the root through a link"
            )));
        }
    }
    Ok(parent.join(relative.file_name().unwrap()))
}
