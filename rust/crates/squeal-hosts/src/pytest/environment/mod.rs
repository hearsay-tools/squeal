//! One worktree-local admission snapshot. No daemon-global environment or interpreter cache.
//! A later read of the same worktree may name the interpreter of an earlier one (032-745).
mod config;
mod discover;
mod hash;
mod site;
mod stage;
mod toml;
use super::{Project, real, resolve, text};
use crate::identity::NativeIdentity;
pub use config::{Config, find_config, shell_split};
pub use discover::{Discovery, Interpreter, MissingEnvironment, Source, discover};
pub use site::{ImportRoots, MappedModule, Plugin};
use squeal_json::{object, to_string};
use squeal_keys::{
    environment::{CoreEnvironment, RunnerEnvironment},
    js::sorted_unique,
};
use squeal_worktree::WorktreeEnv;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

fn optional(path: &Path) -> io::Result<Option<String>> {
    match fs::read(path) {
        Ok(data) => Ok(Some(String::from_utf8_lossy(&data).into_owned())),
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(None)
        }
        Err(e) => Err(io::Error::new(e.kind(), format!("{}: {e}", path.display()))),
    }
}

pub struct Environment<'a> {
    pub(crate) tree: &'a WorktreeEnv,
    pub(crate) project: &'a Project,
    pub(crate) vars: hash::Vars,
    pub(super) bytecode: std::sync::OnceLock<std::sync::Arc<super::runtime::Scratch>>,
    pub cwd: PathBuf,
    pub discovery: Discovery,
    pub interpreter: Interpreter,
    pub roots: ImportRoots,
    pub plugins: Vec<Plugin>,
    pub config: Option<Config>,
    pub hash: String,
    pub fingerprint: String,
    pub version: String,
    pub linked: Option<Linked>,
}

/// The name in the worktree and the text of a `pyvenv.cfg` that is there
/// through a link only. No listing of the worktree has this file, so the
/// environment answers for it (032-925). An environment of conda has none.
pub type Linked = (String, Option<String>);

/// Also when the link leads to another folder of the worktree: a listing never
/// looks behind one.
fn linked(root: &Path, discovery: &Discovery, files: &site::Files) -> Option<Linked> {
    let env = discovery.env.strip_prefix(root).ok()?;
    if real(&discovery.env) == real(root).join(env) {
        return None;
    }
    Some((text(&env.join("pyvenv.cfg")), files.cfg.clone()))
}

impl Environment<'_> {
    pub fn core_environment(&self, allowlisted: Vec<(String, String)>) -> CoreEnvironment {
        NativeIdentity::current().core_environment(&self.hash, allowlisted)
    }
    /// Wave 8b supplies the in-tree closure of entry points and explicitly named plugins.
    pub fn runner_environment(&self, mut plugin_paths: Vec<String>) -> RunnerEnvironment {
        let root = self.tree.root();
        let p = self.project;
        let cwd = super::batches::relative(root, &self.cwd);
        let resolved = object! {
            "cwd" => cwd, "python" => p.python.as_deref(),
            "include" => &p.include, "exclude" => &p.exclude,
            "state" => "ready", "hash" => &self.hash,
        };
        for path in self
            .config
            .iter()
            .map(|c| c.path.clone())
            .chain([self.discovery.env.join("pyvenv.cfg")])
        {
            if let Ok(rel) = path.strip_prefix(root) {
                let rel = text(rel);
                if self.linked.as_ref().is_none_or(|(name, _)| *name != rel) {
                    plugin_paths.push(rel);
                }
            }
        }
        RunnerEnvironment {
            project: p.name.clone(),
            runner_name: "pytest".into(),
            runner_version: self.version.clone(),
            adapter_version: "4".into(),
            resolved_config: to_string(&resolved),
            files: sorted_unique(plugin_paths),
        }
    }
    /// Goes on with what an earlier read of the same installation compiled.
    /// The worktree's own files are never in it (032-734).
    pub fn warm_from(&self, old: &Self) {
        if (&self.hash, &self.fingerprint) == (&old.hash, &old.fingerprint)
            && self.discovery == old.discovery
            && let Some(compiled) = old.bytecode.get()
        {
            let _ = self.bytecode.set(compiled.clone());
        }
    }
    pub fn is_current(&self) -> io::Result<bool> {
        let root = self.tree.root();
        if discover(self.tree, self.project)? != self.discovery
            || find_config(root, &self.cwd)? != self.config
        {
            return Ok(false);
        }
        let files = site::Files::read(&self.discovery)?;
        Ok(files.selection()?.2 == self.fingerprint
            && linked(root, &self.discovery, &files) == self.linked
            && hash::editables(root, &files).is_ok()
            && installed(&files))
    }
}
fn installed(files: &site::Files) -> bool {
    files
        .site
        .as_ref()
        .is_some_and(|s| s.join("pytest/__init__.py").is_file())
}

/// A missing, broken or unsupported install is unavailable, never a passing run.
pub fn read_environment<'a>(
    tree: &'a WorktreeEnv,
    project: &'a Project,
) -> io::Result<Environment<'a>> {
    read_environment_cancellable(tree, project, None, None)
}
/// `known`: what the interpreter said in an earlier read of this worktree.
pub fn read_environment_cancellable<'a>(
    tree: &'a WorktreeEnv,
    project: &'a Project,
    known: Option<&Interpreter>,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> io::Result<Environment<'a>> {
    let cwd = project.directory(tree)?;
    let discovery = discover(tree, project)?;
    let files = site::Files::read(&discovery)?;
    if !installed(&files) {
        return Err(io::Error::other(format!(
            "pytest is not installed in {}",
            discovery.env.display()
        )));
    }
    let stems = hash::editables(tree.root(), &files)?;
    let interpreter = discover::query(tree, &discovery.python, known, cancel)?;
    let vars = hash::activate(tree.vars().clone(), project, &discovery.env)?;
    let config = find_config(tree.root(), &cwd)?;
    let version = files
        .entries
        .iter()
        .find_map(|name| {
            name.strip_prefix("pytest-")?
                .strip_suffix(".dist-info")
                .filter(|v| v.starts_with(|c: char| c.is_ascii_digit()) && !v.contains('-'))
        })
        .unwrap_or("unknown")
        .to_owned();
    let hash = hash::hash(
        tree.root(),
        project,
        &files,
        &stems,
        &interpreter,
        config.as_ref(),
        &vars,
    );
    let (roots, plugins, fingerprint) = files.selection()?;
    let linked = linked(tree.root(), &discovery, &files);
    Ok(Environment {
        bytecode: Default::default(),
        tree,
        project,
        vars,
        cwd,
        discovery,
        interpreter,
        config,
        hash,
        version,
        roots,
        plugins,
        fingerprint,
        linked,
    })
}
