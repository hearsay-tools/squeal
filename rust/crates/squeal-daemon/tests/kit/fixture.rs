//! Bind only path prefixes. In particular neither fixture source nor the
//! symlink used to select a Python environment may be rewritten.
use super::*;
use squeal_engine::assembly::{Registration, kit::Change};
use std::{collections::BTreeSet, ffi::OsStr, io, os::unix::fs::symlink, path::PathBuf};

pub(super) struct Fixture<'a> {
    pub plan: &'a Value,
    pub bindings: &'a Value,
    pub external: BTreeSet<PathBuf>,
}

impl Fixture<'_> {
    fn bind(&self, path: &str) -> PathBuf {
        if !path.starts_with('$') {
            assert!(Path::new(path).is_relative());
            return path.into();
        }
        let mut parts = path.splitn(2, '/');
        let prefix = parts.next().unwrap();
        let base = PathBuf::from(text(&self.bindings[prefix]));
        match parts.next() {
            Some(relative) => base.join(relative),
            None => base,
        }
    }

    fn write(&mut self, root: &Path, path: &Path, body: &str) {
        if path.is_absolute() {
            let parent = path.parent().unwrap();
            if self.external.insert(parent.to_owned()) {
                // Only newly created package directories belong to this play.
                fs::create_dir(parent).unwrap();
            }
        }
        let at = root.join(path);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(at, body).unwrap();
    }

    fn files(&mut self, root: &Path, files: &Value) {
        for (key, body) in files.as_object().unwrap().iter() {
            self.write(root, &self.bind(key.as_str().unwrap()), text(body));
        }
    }

    pub fn plant(&mut self, root: &Path) {
        fs::write(
            root.join(".gitignore"),
            "node_modules/\n*.started\n__pycache__/\n.pytest_cache/\n",
        )
        .unwrap();
        self.files(root, &self.plan["files"]);
        for (key, target) in self.plan["links"].as_object().unwrap().iter() {
            let at = root.join(key.as_str().unwrap());
            fs::create_dir_all(at.parent().unwrap()).unwrap();
            symlink(self.bind(text(target)), at).unwrap();
        }
        let mut policy = self.plan["policy"].as_object().unwrap().clone();
        for group in ["nodeTest", "pytest", "jest"] {
            if let Some(projects) = policy.get(group) {
                let projects = array(projects)
                    .iter()
                    .map(|project| self.project(group, project))
                    .collect::<Vec<_>>();
                policy.insert(group, projects);
            }
        }
        fs::write(
            root.join("squeal.config.json"),
            Value::Object(policy).to_string(),
        )
        .unwrap();
    }

    fn project(&self, group: &str, project: &Value) -> Object {
        let mut fields = Object::new();
        for (key, value) in project.as_object().unwrap().iter() {
            let key = key.as_str().unwrap();
            match (group, key) {
                // The exported adapter policy is settled. Both config readers
                // reject explicit empty glob lists and restore [] on omission.
                ("jest", "include" | "exclude") if array(value).is_empty() => (),
                ("nodeTest", "node") | ("pytest", "python") => {
                    fields.insert(key, self.bind(text(value)).to_str().unwrap());
                }
                _ => fields.insert(key, value.clone()),
            }
        }
        fields
    }

    pub fn registration(&self, repo: &Repo, root: &Path, incarnation: &str) -> Registration {
        repo.registration_with(root, incarnation, |vars| {
            for (key, val) in self.plan["env"].as_object().unwrap().iter() {
                vars.insert(key.as_str().unwrap().into(), text(val).into());
            }
            for key in array(&self.plan["unset"]) {
                vars.remove(OsStr::new(text(key)));
            }
        })
    }

    pub fn edit(&mut self, root: &Path, op: &Value) -> (String, Change) {
        let write = &op["write"];
        let path = self.bind(text(&write["path"]));
        let file = root.join(&path);
        let before = match file.metadata() {
            Ok(m) => Some(m),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => panic!("{}: {e}", file.display()),
        };
        assert_eq!(op["added"], Value::Bool(before.is_none()));
        self.write(root, &path, text(&write["text"]));
        for old in array(&write["remove"]) {
            let at = root.join(self.bind(text(old)));
            fs::remove_file(&at).unwrap();
            let parent = at.parent().unwrap();
            if self.external.contains(parent) && parent.read_dir().unwrap().next().is_none() {
                fs::remove_dir(parent).unwrap();
                self.external.remove(parent);
            }
        }
        self.files(root, &write["beside"]);
        let change = if before.is_none() {
            Change::Add
        } else {
            Change::Change
        };
        if op["sameStat"].as_bool().unwrap() {
            let mtime = before.unwrap().modified().unwrap();
            fs::File::options()
                .write(true)
                .open(file)
                .unwrap()
                .set_modified(mtime)
                .unwrap();
        }
        (path.into_os_string().into_string().unwrap(), change)
    }
}
