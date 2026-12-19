//! Validate every requested condition against both commits before running a test.
use super::{
    Stop,
    args::{Args, outside},
    checkout::Checkout,
};
use crate::{Io, code::relative, code_gate::runner::Vars};
use squeal_ci::git_names::git;
use squeal_json::{Value, object};
use std::{
    env, fs,
    path::{Path, PathBuf},
    time::Instant,
};

#[derive(Default)]
pub struct Conditions {
    pub repo: Vec<String>,
    home: PathBuf,
    hidden: Vec<String>,
    keep: Vec<String>,
    pub given: Vec<Value>,
}
impl Conditions {
    pub fn new(
        io: &Io<'_>,
        root: &Path,
        args: &Args,
        commits: [&str; 2],
        end: Instant,
    ) -> Result<Self, String> {
        let mut c = Self {
            home: (io.env)("HOME").unwrap_or_default().into(),
            ..Self::default()
        };
        for name in &args.without {
            let path = relative(root, &io.cwd, name);
            let place = if outside(&path) {
                let rel = relative(&c.home, &io.cwd, name);
                if !c.home.is_absolute() || outside(&rel) {
                    return Err(format!(
                        "--without {name}: only a path in the repository or under HOME can be hidden"
                    ));
                }
                c.hidden.push(rel);
                "home"
            } else {
                if path.is_empty() || Path::new(&path).starts_with(".git") {
                    return Err(format!(
                        "--without {name}: the repository and its .git cannot be hidden"
                    ));
                }
                for commit in commits {
                    for part in Path::new(&path)
                        .ancestors()
                        .filter(|p| !p.as_os_str().is_empty())
                    {
                        if git(
                            root,
                            &[
                                "--literal-pathspecs",
                                "ls-tree",
                                commit,
                                "--",
                                part.to_str().unwrap(),
                            ],
                        )?
                        .starts_with("120000 ")
                        {
                            return Err(format!(
                                "--without {name}: {} is a link at {}; a hidden path must not be a link or lie under one",
                                part.display(),
                                &commit[..9]
                            ));
                        }
                    }
                }
                c.repo.push(path);
                "repository"
            };
            c.given.push(object! {"path"=>name,"where"=>place});
        }
        if !c.hidden.is_empty() && args.env.iter().any(|(k, _)| k == "HOME") {
            return Err("--env HOME cannot be given with a --without path under HOME: that run has its own HOME".into());
        }
        for name in &args.keep {
            if c.hidden.is_empty() {
                return Err(format!(
                    "--home-keep {name} needs a --without path under HOME"
                ));
            }
            let rel = relative(&c.home, &io.cwd, name);
            if outside(&rel) || c.hidden(&rel) {
                return Err(format!(
                    "--home-keep {name}: only a visible path under HOME can be kept"
                ));
            }
            if rel.is_empty() || env::temp_dir().starts_with(c.home.join(&rel)) {
                return Err("--home-keep cannot include the proof's temporary directory".into());
            }
            // Budget exhaustion will stop checkout before it starts, not a usage error.
            if let Err(Stop::Setup(e)) = c.copy(Path::new(&rel), None, end) {
                return Err(format!("--home-keep {name}: {e}"));
            }
            c.keep.push(rel);
        }
        Ok(c)
    }
    fn hidden(&self, path: &str) -> bool {
        self.hidden.iter().any(|h| Path::new(path).starts_with(h))
    }
    fn copy(&self, path: &Path, dest: Option<&Path>, end: Instant) -> Result<(), Stop> {
        if self.hidden(&path.to_string_lossy()) {
            return Ok(());
        }
        Stop::left(end)?;
        let src = self.home.join(path);
        if dest.is_some_and(|p| p.starts_with(&src)) {
            return Err("kept path contains the temporary checkout".into());
        }
        for p in path.ancestors() {
            if self.home.join(p).is_symlink() {
                return Err(
                    format!("~/{} is a link; a kept path must hold none", p.display()).into(),
                );
            }
        }
        let m = fs::symlink_metadata(&src)?;
        if m.is_dir() {
            if let Some(d) = dest {
                fs::create_dir_all(d.join(path))?
            }
            for item in fs::read_dir(src)? {
                self.copy(&path.join(item?.file_name()), dest, end)?
            }
        } else if m.is_file()
            && let Some(d) = dest
        {
            let target = d.join(path);
            fs::create_dir_all(target.parent().unwrap())?;
            fs::copy(src, target)?;
        }
        Ok(())
    }
    pub(super) fn apply(
        &self,
        args: &Args,
        checkout: &Checkout,
        vars: &mut Vars,
        end: Instant,
    ) -> Result<(), Stop> {
        for (k, v) in &args.env {
            if let Some(v) = v {
                vars.insert(k.into(), v.into());
            } else {
                vars.remove(std::ffi::OsStr::new(k));
            }
        }
        if !self.hidden.is_empty() {
            let home = checkout.dir.path().join("home");
            fs::create_dir(&home)?;
            for p in &self.keep {
                self.copy(Path::new(p), Some(&home), end)?
            }
            vars.insert("HOME".into(), home.into());
        }
        for path in &self.repo {
            if Path::new(path)
                .ancestors()
                .any(|p| checkout.tree.join(p).is_symlink())
            {
                return Err(format!("cannot hide linked path {path}").into());
            }
            let p = checkout.tree.join(path);
            if p.is_dir() {
                fs::remove_dir_all(&p)?
            } else if p.try_exists()? {
                fs::remove_file(p)?
            }
        }
        Ok(())
    }
}
