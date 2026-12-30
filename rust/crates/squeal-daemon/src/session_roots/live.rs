//! Bind only clones named by this invocation. Session digests never authorize
//! an arbitrary filesystem path. A first hook requires an opted-in project.
use super::{Binding, SessionRoots, paths, require};
use crate::scratch::Scratch;
use squeal_hooks::{
    Harness,
    shell::{Location, Roots},
};
use squeal_json::JsString;
use std::{
    fs, io,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    time::Instant,
};

pub struct LiveRoots {
    cwd: PathBuf,
    harness: Harness,
    project: Option<PathBuf>,
    routes: Option<SessionRoots>,
    by: Instant,
    refused: Option<io::Error>,
}

impl LiveRoots {
    /// `by`: until when a hook may wait to store its route.
    pub fn new(cwd: &Path, harness: Harness, project: Option<&JsString>, by: Instant) -> Self {
        Self {
            cwd: cwd.into(),
            harness,
            project: project.and_then(JsString::as_str).map(PathBuf::from),
            routes: None,
            by,
            refused: None,
        }
    }

    /// Why the last `locate` found no root in a repository that has Squeal.
    pub fn take_refused(&mut self) -> Option<io::Error> {
        self.refused.take()
    }

    pub fn lookup(&mut self, at: &Location) -> io::Result<Scratch> {
        let routes = self.routes.as_mut().ok_or(io::ErrorKind::NotFound)?;
        if let Some(error) = routes.take_error() {
            return Err(error);
        }
        routes.lookup(at).cloned()
    }

    fn wanted(&self, path: &Path) -> bool {
        let path = paths::resolve(&self.cwd, path);
        path.is_ok_and(|p| matches!(paths::nearest(&p), Ok(Some(root)) if Scratch::wanted(root)))
    }

    fn bind(&mut self, path: &Path, create: bool) -> io::Result<()> {
        let path = paths::resolve(&self.cwd, path)?;
        let Some(root) = paths::nearest(&path)? else {
            return Ok(());
        };
        if self.routes.as_ref().is_some_and(|r| {
            r.bindings
                .iter()
                .any(|b| Path::new(&b.location.root) == root)
        }) {
            return Ok(());
        }
        let layout = match Scratch::open_live(root) {
            Ok(s) => s,
            Err(e) if e.kind() == io::ErrorKind::NotFound && create => {
                if !Scratch::opted_in(root)? {
                    return Ok(());
                }
                Scratch::ensure_live(root)?
            }
            Err(e) => return Err(e),
        };
        let dir = layout.socket()?.with_file_name("sessions");
        if let Some(routes) = &mut self.routes {
            require(
                routes.directory.same_path(&dir)
                    && !root.starts_with(&dir)
                    && !dir.starts_with(layout.common_dir()),
            )?;
            routes.bindings.push(Binding::new(root, &layout)?);
        } else {
            if let Err(e) = fs::DirBuilder::new().mode(0o700).create(&dir)
                && e.kind() != io::ErrorKind::AlreadyExists
            {
                return Err(e);
            }
            let routes = SessionRoots::new(&dir, &self.cwd, self.harness, &[(root, &layout)])?;
            self.routes = Some(routes.until(self.by));
        }
        Ok(())
    }
}

impl Roots for LiveRoots {
    fn locate(&mut self, cwd: &JsString) -> Option<Location> {
        let path = Path::new(cwd.as_str()?);
        if let Err(e) = self.bind(path, true) {
            self.refused = self.wanted(path).then_some(e);
            return None;
        }
        self.routes.as_mut()?.locate(cwd)
    }
    fn locate_existing(&mut self, cwd: &JsString) -> Option<Location> {
        self.bind(Path::new(cwd.as_str()?), false).ok()?;
        self.routes.as_mut()?.locate(cwd)
    }
    fn get(&mut self, key: &JsString) -> Option<Location> {
        // A retained parent can be the entry worktree or Claude's project,
        // even when a tool is now running in another directory.
        let _ = self.bind(&self.cwd.clone(), false);
        if let Some(project) = self.project.clone() {
            let _ = self.bind(&project, false);
        }
        self.routes.as_mut()?.retained(key, |routes, id| {
            // Subagent tools and Stop can name only the parent. Recover the
            // saved binding from Git, even if Start had no time to register
            // a consumer. Never read a path from the session or the store.
            routes.bindings.iter().find_map(|bound| {
                let scratch = &bound.scratch;
                scratch.find_worktree(self.by, |root| {
                    if root == Path::new(&bound.location.root)
                        || root.starts_with(&routes.directory.path)
                    {
                        return None;
                    }
                    let binding = Binding::new(root, scratch).ok()?;
                    (binding.id == id).then_some(binding)
                })
            })
        })
    }
    fn set(&mut self, key: &JsString, at: &Location) {
        if let Some(r) = &mut self.routes {
            r.set(key, at);
        }
    }
    fn forget(&mut self, key: &JsString) {
        if let Some(r) = &mut self.routes {
            r.forget(key);
        }
    }
}
