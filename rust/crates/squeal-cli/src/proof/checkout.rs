//! Mixed sides use a private git index and worktree. No checkout or config in the caller changes.
use super::{Args, Conditions};
use crate::code_gate::{bounded, runner::Vars};
use squeal_ci::git_names::git;

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Instant,
};

pub(super) fn err(e: std::io::Error) -> String {
    e.to_string()
}
pub struct Checkout {
    pub(super) dir: tempfile::TempDir,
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
