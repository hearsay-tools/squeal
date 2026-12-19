//! Mixed sides use a private git index and worktree. No checkout or config in the caller changes.
use super::{
    Args, Conditions, Stop,
    command::{self, GIT_ENV, install},
};
use crate::code_gate::runner::Vars;

use std::{
    env, fs,
    path::{Path, PathBuf},
    time::Instant,
};

pub struct Checkout {
    pub(super) dir: tempfile::TempDir,
    pub tree: PathBuf,
    pub vars: Vars,
    pub ms: i64,
    pub expected: String,
    pub(super) held: super::held::Held,
    pub absent: Vec<String>,
    pub hidden: Vec<String>,
    pub code: String,
    pub end: Instant,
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
    ) -> Result<Self, Stop> {
        let git = |root: &Path, args: &[&str]| command::git(root, end, args);
        let start = Instant::now();
        let dir = tempfile::tempdir()?;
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
                fs::write(&file, selected)?;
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
        let expected = git(&tree, &["write-tree"])?.trim().to_owned();
        // The index tree includes exactly the intentional test overlays, before
        // the installer can add anything or a condition can hide a path.
        let held = super::held::Held::read(&tree, &expected, end)?;
        let absent = if tests != code {
            command::names(
                root,
                end,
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
        for k in GIT_ENV {
            vars.remove(std::ffi::OsStr::new(k));
        }
        install(&tree, &vars, end)?;
        if !git(&tree, &["diff", "--name-only", "-z", &expected, "--"])?.is_empty() {
            return Err("frozen install changed tracked inputs".into());
        }

        let mut checkout = Self {
            dir,
            tree,
            vars: Vars::new(),
            ms: 0,
            expected,
            held,
            absent,
            code: code.into(),
            end,
            hidden: conditions.map(|c| c.repo.clone()).unwrap_or_default(),
        };
        if let Some(c) = conditions {
            c.apply(args, &checkout, &mut vars, end)?
        }
        Stop::left(end)?;
        checkout.vars = vars;
        checkout.ms = start.elapsed().as_millis() as i64;
        Ok(checkout)
    }
}
