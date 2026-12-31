//! Runner-side key inputs. No hashing or inference of missing evidence here.
use super::shared::{FileImports, Shared};
use crate::{WireError, WireError::Invalid, text};
use squeal_json::{JsString, Value};
use squeal_keys::environment::RunnerEnvironment;
use squeal_keys::packages::{PackageImport, RunnerPackages};
use squeal_store::repos::TestFileRef;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct Environment {
    pub runner: RunnerEnvironment,
    pub root: Option<String>,
    pub observed_loads: bool,
    /// The folder that a filter of a typed `vitest run` is matched from
    /// (032-899). Never a hash input.
    pub filters_from: Option<String>,
    /// Vitest's env files, there or not (032-1096). Only one that is there is a
    /// hash input. When one comes, goes or changes, the host starts anew.
    pub optional_files: Vec<String>,
    /// Another machine may run the tests, and it gets no file that git ignores.
    pub elsewhere: Option<Places>,
    pub packages: Option<RunnerPackages>,
    pub imports: Option<Vec<Arc<FileImports>>>,
    pub roots: Option<Vec<String>>,
    /// Never a hash input. None: every file is walked here (032-1082).
    pub walks: Option<WalkSettings>,
}

/// Which files of a project a machine runs, and what stands there that ours do not
/// say (032-1263). Its lane knows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places {
    /// The recorder's word for the settings of the repository there (`configNow`).
    /// None: not known, or more than a key can hold.
    pub settings: Option<String>,
    /// Globs of the files that only run here.
    pub here: Vec<JsString>,
    /// Globs of those that can run on either side, and the paths of more of them.
    pub either: Vec<JsString>,
    pub files: Vec<JsString>,
}
impl Places {
    pub fn json(&self) -> Value {
        squeal_json::object! {
            "settings" => self.settings.as_deref(),
            "here" => self.here.clone(),
            "either" => self.either.clone(),
            "files" => self.files.clone(),
        }
    }
    pub fn read(v: &Value) -> Self {
        let names = |field: &str| {
            let names = v[field].as_array().into_iter().flatten();
            names.filter_map(Value::as_js_str).cloned().collect()
        };
        Self {
            settings: v["settings"].as_str().map(Into::into),
            here: names("here"),
            either: names("either"),
            files: names("files"),
        }
    }
}

/// What leads the imports of a project, as far as only the runner knows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalkSettings {
    pub settings: String,
    /// What the aliases name, there or not.
    pub targets: Vec<String>,
    /// Every file in them can take an import over.
    pub folders: Vec<String>,
}

#[derive(Debug)]
pub struct Closure {
    pub test_file: TestFileRef,
    pub paths: Vec<Arc<str>>,
    pub packages: Option<RunnerPackages>,
    pub imports: Option<Vec<Arc<FileImports>>>,
    pub globs: Option<Vec<ModuleGlobs>>,
    /// It depends on something that no list here names (032-1082).
    pub own_walk: bool,
}

impl Closure {
    /// The paths as text of their own, for a command that works on one list.
    pub fn own_paths(&self) -> Vec<String> {
        self.paths.iter().map(|p| p.to_string()).collect()
    }
    pub fn names(&self, path: &str) -> bool {
        self.paths.iter().any(|p| **p == *path)
    }
}

#[derive(Debug)]
pub struct ModuleGlobs {
    pub path: String,
    pub directories: Vec<String>,
    pub recursive: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Affected {
    pub direct: Vec<TestFileRef>,
    pub transitive: Vec<TestFileRef>,
}

#[derive(Debug)]
pub struct Invalidation {
    pub recreated_projects: Vec<String>,
    pub relist: Option<bool>,
}

pub(super) fn string(v: &Value, field: &'static str) -> Result<String, WireError> {
    v.as_str().map(str::to_owned).ok_or(Invalid(field))
}

pub(super) fn list<T>(
    v: &Value,
    field: &'static str,
    mut item: impl FnMut(&Value) -> Result<T, WireError>,
) -> Result<Vec<T>, WireError> {
    let items = v.as_array().ok_or(Invalid(field))?;
    // `collect` cannot know the length, and leaves up to twice the room.
    let mut all = Vec::with_capacity(items.len());
    for v in items {
        all.push(item(v)?);
    }
    Ok(all)
}

fn strings(v: &Value, field: &'static str) -> Result<Vec<String>, WireError> {
    list(v, field, |s| string(s, field))
}

fn flag(v: &Value, field: &'static str) -> Result<bool, WireError> {
    match v.get(field) {
        None => Ok(false),
        Some(value) => value.as_bool().ok_or(Invalid(field)),
    }
}

fn package_import(v: &Value) -> Result<PackageImport, WireError> {
    Ok(PackageImport {
        from: string(&v["from"], "package.from")?,
        name: text(&v["name"], "package.name")?,
        manifest: flag(v, "manifest")?,
    })
}

fn packages(v: &Value) -> Result<Option<RunnerPackages>, WireError> {
    let Some(p) = v.get("packages") else {
        return Ok(None);
    };
    Ok(Some(RunnerPackages {
        imports: list(&p["imports"], "packages.imports", package_import)?,
        builtins: strings(&p["builtins"], "packages.builtins")?,
        runner: p
            .get("runner")
            .map(|r| list(r, "packages.runner", package_import))
            .transpose()?
            .unwrap_or_default(),
    }))
}

fn globs(v: &Value) -> Result<Vec<ModuleGlobs>, WireError> {
    list(v, "globs", |item| {
        Ok(ModuleGlobs {
            path: string(&item["path"], "globs.path")?,
            directories: strings(&item["directories"], "globs.directories")?,
            recursive: strings(&item["recursive"], "globs.recursive")?,
        })
    })
}

pub fn environment_entry(item: &Value, shared: &Shared) -> Result<Environment, WireError> {
    Ok(Environment {
        runner: RunnerEnvironment {
            project: string(&item["project"], "environment.project")?,
            runner_name: string(&item["runnerName"], "runnerName")?,
            runner_version: string(&item["runnerVersion"], "runnerVersion")?,
            adapter_version: string(&item["adapterVersion"], "adapterVersion")?,
            resolved_config: string(&item["resolvedConfig"], "resolvedConfig")?,
            files: strings(&item["files"], "environment.files")?,
        },
        root: item
            .get("root")
            .map(|r| string(r, "environment.root"))
            .transpose()?,
        observed_loads: flag(item, "observedLoads")?,
        filters_from: item
            .get("filtersFrom")
            .map(|f| string(f, "environment.filtersFrom"))
            .transpose()?,
        optional_files: item
            .get("optionalFiles")
            .map(|f| strings(f, "environment.optionalFiles"))
            .transpose()?
            .unwrap_or_default(),
        elsewhere: None,
        roots: item
            .get("roots")
            .map(|r| strings(r, "environment.roots"))
            .transpose()?,
        packages: packages(item)?,
        imports: item.get("imports").map(|v| shared.imports(v)).transpose()?,
        walks: item.get("walks").map(walk_settings).transpose()?,
    })
}

pub fn environments(v: Value, shared: &Shared) -> Result<Vec<Environment>, WireError> {
    list(&v, "environment", |item| {
        // A remote-key override needs a different core. Never treat it as local.
        if item.get("core").is_some() {
            return Err(Invalid("core override on local host"));
        }
        environment_entry(item, shared)
    })
}

pub fn closure(v: Value, requested: TestFileRef, shared: &Shared) -> Result<Closure, WireError> {
    if TestFileRef::from_json(&v["testFile"]).as_ref() != Some(&requested) {
        return Err(Invalid("closure.testFile"));
    }
    Ok(Closure {
        test_file: requested,
        paths: shared.strings(&v["paths"], "closure.paths")?,
        packages: packages(&v)?,
        imports: v.get("imports").map(|v| shared.imports(v)).transpose()?,
        globs: v.get("globs").map(globs).transpose()?,
        own_walk: flag(&v, "ownWalk")?,
    })
}

fn walk_settings(v: &Value) -> Result<WalkSettings, WireError> {
    Ok(WalkSettings {
        settings: string(&v["settings"], "walks.settings")?,
        targets: strings(&v["targets"], "walks.targets")?,
        folders: strings(&v["folders"], "walks.folders")?,
    })
}

pub fn files(v: &Value) -> Result<Vec<TestFileRef>, WireError> {
    list(v, "test files", |file| {
        TestFileRef::from_json(file).ok_or(Invalid("test file"))
    })
}

pub fn affected(v: Value) -> Result<Affected, WireError> {
    Ok(Affected {
        direct: files(&v["direct"])?,
        transitive: files(&v["transitive"])?,
    })
}

pub fn invalidation(v: Value) -> Result<Invalidation, WireError> {
    Ok(Invalidation {
        recreated_projects: strings(&v["recreatedProjects"], "recreatedProjects")?,
        relist: v
            .get("relist")
            .map(|r| r.as_bool().ok_or(Invalid("relist")))
            .transpose()?,
    })
}
