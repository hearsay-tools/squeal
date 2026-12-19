//! Mixed sides use a private git index and worktree. No checkout or config in the caller changes.
use super::args::{Args, outside};
use crate::{
    Io,
    code::relative,
    code_gate::{bounded, runner::Vars},
};
use squeal_ci::git_names::git;
use squeal_json::{Value, object};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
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
            c.copy(Path::new(&rel), None, end)
                .map_err(|e| format!("--home-keep {name}: {e}"))?;
            c.keep.push(rel);
        }
        Ok(c)
    }
    fn hidden(&self, path: &str) -> bool {
        self.hidden.iter().any(|h| Path::new(path).starts_with(h))
    }
    fn copy(&self, path: &Path, dest: Option<&Path>, end: Instant) -> Result<(), String> {
        if self.hidden(&path.to_string_lossy()) {
            return Ok(());
        }
        if Instant::now() >= end {
            return Err("budget".into());
        }
        let src = self.home.join(path);
        if dest.is_some_and(|p| p.starts_with(&src)) {
            return Err("kept path contains the temporary checkout".into());
        }
        for p in path.ancestors() {
            if self.home.join(p).is_symlink() {
                return Err(format!(
                    "~/{} is a link; a kept path must hold none",
                    p.display()
                ));
            }
        }
        let m = fs::symlink_metadata(&src).map_err(err)?;
        if m.is_dir() {
            if let Some(d) = dest {
                fs::create_dir_all(d.join(path)).map_err(err)?
            }
            for item in fs::read_dir(src).map_err(err)? {
                self.copy(&path.join(item.map_err(err)?.file_name()), dest, end)?
            }
        } else if m.is_file()
            && let Some(d) = dest
        {
            let target = d.join(path);
            fs::create_dir_all(target.parent().unwrap()).map_err(err)?;
            fs::copy(src, target).map_err(err)?;
        }
        Ok(())
    }
    fn apply(
        &self,
        args: &Args,
        checkout: &Checkout,
        vars: &mut Vars,
        end: Instant,
    ) -> Result<(), String> {
        for (k, v) in &args.env {
            if let Some(v) = v {
                vars.insert(k.into(), v.into());
            } else {
                vars.remove(std::ffi::OsStr::new(k));
            }
        }
        if !self.hidden.is_empty() {
            let home = checkout.dir.path().join("home");
            fs::create_dir(&home).map_err(err)?;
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
                return Err(format!("cannot hide linked path {path}"));
            }
            let p = checkout.tree.join(path);
            if p.is_dir() {
                fs::remove_dir_all(&p).map_err(err)?
            } else if p.try_exists().map_err(err)? {
                fs::remove_file(p).map_err(err)?
            }
        }
        Ok(())
    }
}
fn err(e: std::io::Error) -> String {
    e.to_string()
}
pub struct Checkout {
    dir: tempfile::TempDir,
    pub tree: PathBuf,
    pub vars: Vars,
    pub ms: i64,
    pub expected: String,
    pub absent: Vec<String>,
    pub hidden: Vec<String>,
    pub code: String,
}
impl Checkout {
    pub fn make(
        root: &Path,
        code: &str,
        tests: &str,
        paths: &[String],
        args: &Args,
        conditions: Option<&Conditions>,
        end: Instant,
    ) -> Result<Self, String> {
        let start = Instant::now();
        let dir = tempfile::tempdir().map_err(err)?;
        let tree = dir.path().join("tree");
        git(
            root,
            &[
                "clone",
                "--quiet",
                "--shared",
                "--no-checkout",
                "--",
                root.to_str().ok_or("invalid worktree")?,
                tree.to_str().ok_or("invalid temp path")?,
            ],
        )?;
        git(&tree, &["checkout", "--quiet", "--detach", code])?;
        if tests != code {
            let mut selected = Vec::new();
            for name in paths.iter().filter(|p| args.test_side(p)) {
                selected.extend(name.as_bytes());
                selected.push(0u8)
            }
            if !selected.is_empty() {
                let file = dir.path().join("overlay");
                fs::write(&file, selected).map_err(err)?;
                git(
                    &tree,
                    &[
                        "--literal-pathspecs",
                        "restore",
                        "--staged",
                        "--worktree",
                        "--source",
                        tests,
                        "--pathspec-file-nul",
                        &format!("--pathspec-from-file={}", file.display()),
                    ],
                )?;
            }
        }
        let expected = git(&tree, &["write-tree"])?;
        let absent = if tests != code {
            super::names(
                root,
                &[
                    "diff",
                    "--diff-filter=A",
                    "--no-renames",
                    "--name-only",
                    "-z",
                    code,
                    tests,
                    "--",
                ],
            )?
            .into_iter()
            .filter(|p| !args.test_side(p))
            .collect()
        } else {
            Vec::new()
        };
        let mut vars: Vars = env::vars_os().collect();
        // A caller can be a git hook. Its index must never become the checkout's.
        for k in [
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_INDEX_FILE",
            "GIT_COMMON_DIR",
            "GIT_OBJECT_DIRECTORY",
        ] {
            vars.remove(std::ffi::OsStr::new(k));
        }
        install(&tree, &vars, end.min(crate::code_gate::deadline(300)))?;
        if !git(&tree, &["diff", "--name-only", "-z", &expected, "--"])?.is_empty() {
            return Err("frozen install changed tracked inputs".into());
        }

        let mut checkout = Self {
            dir,
            tree,
            vars: Vars::new(),
            ms: 0,
            expected,
            absent,
            code: code.into(),
            hidden: conditions.map(|c| c.repo.clone()).unwrap_or_default(),
        };
        if let Some(c) = conditions {
            c.apply(args, &checkout, &mut vars, end)?
        }
        checkout.vars = vars;
        checkout.ms = start.elapsed().as_millis() as i64;
        Ok(checkout)
    }
}
fn install(tree: &Path, vars: &Vars, end: Instant) -> Result<(), String> {
    for (lock, program, args) in [
        (
            "pnpm-lock.yaml",
            "pnpm",
            &["install", "--frozen-lockfile"][..],
        ),
        ("package-lock.json", "npm", &["ci"][..]),
        ("yarn.lock", "yarn", &["install", "--frozen-lockfile"][..]),
    ] {
        if tree.join(lock).is_file() {
            return bounded(
                Command::new(program)
                    .env_clear()
                    .envs(vars)
                    .args(args)
                    .current_dir(tree)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null()),
                end,
            );
        }
    }
    Ok(())
}
