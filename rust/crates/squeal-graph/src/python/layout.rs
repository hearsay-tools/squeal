//! Per-backend editable layouts. A .pth path participates in PathFinder;
//! mappings are only consulted after all of those paths have missed.
use super::{
    derive::{DerivedRoots, Finder, MappedModule, clean, name, names, normalize},
    project::Value,
};
use std::path::{Path, PathBuf};

struct Layout<'a> {
    root: &'a Path,
    dir: &'a Path,
    project: &'a Value,
    name: &'a str,
    out: &'a mut DerivedRoots,
    entries: &'a mut Vec<(String, PathBuf)>,
}

pub(super) fn add(
    root: &Path,
    dir: &Path,
    project: &Value,
    out: &mut DerivedRoots,
    entries: &mut Vec<(String, PathBuf)>,
) {
    let name = name(project).unwrap_or_default();
    let mut sink = Layout {
        root,
        dir,
        project,
        name,
        out,
        entries,
    };
    let backend = project.string("build-system.build-backend").unwrap_or("");
    let n = normalize(name);
    let module = name.replace(['-', '.'], "_");
    if backend.starts_with("hatchling") {
        sink.hatch(&module, &n);
    } else if backend.starts_with("setuptools") {
        sink.setuptools();
    } else if backend.starts_with("pdm.backend") {
        let default =
            if dir.join("src").is_dir() && project.get("tool.pdm.build.includes").is_none() {
                "src"
            } else {
                ""
            };
        let base = project
            .string("tool.pdm.build.package-dir")
            .unwrap_or(default);
        if project
            .string("tool.pdm.build.editable-backend")
            .is_some_and(|s| s != "path")
        {
            sink.note("pdm editables backend not read");
        }
        sink.entry(&format!("_editable_impl_{n}"), base);
    } else if backend.starts_with("flit_core") {
        let m = project.string("tool.flit.module.name").unwrap_or(&module);
        let path = dir.join("src").join(m.replace('.', "/"));
        sink.entry(
            m,
            if path.is_dir() || path.with_extension("py").is_file() {
                "src"
            } else {
                ""
            },
        );
    } else if backend.starts_with("poetry.core") {
        if let Some(declared) = project.get("tool.poetry.packages") {
            for p in declared.list() {
                sink.entry(&module, p.string("from").unwrap_or("."));
            }
        } else {
            sink.entry(
                &module,
                if dir.join("src").join(&module).is_dir() {
                    "src"
                } else {
                    "."
                },
            );
        }
    } else if backend == "uv_build" {
        sink.entry(
            &n,
            project
                .string("tool.uv.build-backend.module-root")
                .unwrap_or("src"),
        );
    } else {
        sink.note(&format!(
            "build backend \"{backend}\" not read; resolved with an environment only"
        ));
    }
}

impl Layout<'_> {
    fn entry(&mut self, stem: &str, base: impl AsRef<Path>) {
        self.entries
            .push((format!("{stem}.pth"), self.dir.join(base)));
    }
    fn note(&mut self, text: &str) {
        let rel = self.dir.strip_prefix(self.root).unwrap_or(self.dir);
        let prefix = if rel.as_os_str().is_empty() {
            ".".into()
        } else {
            rel.to_string_lossy()
        };
        self.out.notes.push(format!("{prefix}: {text}"));
    }
    fn hatch(&mut self, module: &str, n: &str) {
        let empty = Value::default();
        let build = self.project.get("tool.hatch.build").unwrap_or(&empty);
        let get = |key: &str| {
            build
                .get("targets.wheel")
                .and_then(|w| w.get(key))
                .or_else(|| build.get(key))
        };
        if let Some(dirs) = get("dev-mode-dirs") {
            for d in dirs.list().iter().filter_map(Value::text) {
                self.entry(&format!("_{n}"), d);
            }
            return;
        }
        if get("include").is_some() {
            self.note("hatch include globs not read");
        }
        let mut exposed = Vec::new();
        for key in ["packages", "only-include"] {
            if let Some(v) = get(key) {
                exposed.extend(
                    v.list()
                        .iter()
                        .filter_map(Value::text)
                        .map(|s| self.dir.join(s)),
                );
            }
        }
        if ["packages", "only-include", "include"]
            .iter()
            .all(|k| get(k).is_none())
        {
            for candidate in [module, n] {
                let flat = self.dir.join(candidate);
                let src = self.dir.join("src").join(candidate);
                if flat.join("__init__.py").is_file() {
                    exposed.push(flat);
                } else if src.join("__init__.py").is_file() {
                    exposed.push(src);
                } else if flat.with_extension("py").is_file() {
                    exposed.push(flat.with_extension("py"));
                } else {
                    continue;
                }
                break;
            }
        }
        for path in exposed {
            if matches!(get("dev-mode-exact"), Some(Value::Bool(true))) {
                let file = path.file_name().unwrap_or_default().to_string_lossy();
                let module = file.strip_suffix(".py").unwrap_or(&file).to_owned();
                let path = if path.is_dir() {
                    path.join("__init__.py")
                } else {
                    path
                };
                self.out.mapped.push(MappedModule {
                    module,
                    path: clean(&path),
                    finder: Finder::Editables,
                });
            } else if let Some(parent) = path.parent() {
                self.entry(&format!("_editable_impl_{n}"), parent);
            }
        }
    }
    fn setuptools(&mut self) {
        let empty = Value::default();
        let st = self.project.get("tool.setuptools").unwrap_or(&empty);
        if self.dir.join("setup.py").is_file() {
            self.note("setup.py present; its code is not read, resolved with an environment only");
        }
        let dirs = st.get("package-dir").and_then(Value::table);
        let get = |key: &str| dirs?.get(key)?.text();
        let mut base = get("").filter(|_| dirs.is_some_and(|d| d.len() == 1));
        if st.get("packages.find.where").is_some() {
            match st.strings("packages.find.where").as_slice() {
                [dir] => base = Some(*dir),
                _ => self.note("several packages.find.where; the finder mapping is not read"),
            }
        } else if dirs.is_none() && st.get("packages").is_none() && self.dir.join("src").is_dir() {
            base = Some("src");
        }
        if let Some(base) = base {
            let version = self.project.string("project.version").unwrap_or("0");
            self.entry(
                &format!("__editable__.{}-{version}", normalize(self.name)),
                base,
            );
            return;
        }
        let packages = if matches!(st.get("packages"), Some(Value::List(_))) {
            st.strings("packages")
                .into_iter()
                .filter(|p| !p.contains('.'))
                .map(str::to_owned)
                .collect::<Vec<_>>()
        } else {
            names(self.dir)
                .into_iter()
                .filter(|p| {
                    !matches!(
                        p.as_str(),
                        "test"
                            | "tests"
                            | "doc"
                            | "docs"
                            | "example"
                            | "examples"
                            | "build"
                            | "dist"
                    ) && self.dir.join(p).join("__init__.py").is_file()
                })
                .collect()
        };
        for module in packages {
            let base = get(&module)
                .map(PathBuf::from)
                .unwrap_or_else(|| Path::new(get("").unwrap_or("")).join(&module));
            self.out.mapped.push(MappedModule {
                module,
                path: clean(&self.dir.join(base)),
                finder: Finder::Setuptools,
            });
        }
    }
}
