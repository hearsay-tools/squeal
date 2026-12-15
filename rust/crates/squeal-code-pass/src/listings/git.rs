//! Git reads use the caller's worktree, never the repository of an enclosing hook.

use super::{byte_names, text_name};
use squeal_exec::{Call, Ended, Env, Policy, collect};
use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const REPO_ENV: &[&str] = &[
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_OBJECT_DIRECTORY",
];

pub(super) fn read(root: &Path, args: &[&str]) -> io::Result<Vec<u8>> {
    let argv: Vec<_> = args.iter().map(OsStr::new).collect();
    let call = Call {
        cwd: Some(root),
        env: Env::Inherit {
            set: &[("GIT_OPTIONAL_LOCKS", "0")],
            remove: REPO_ENV,
        },
        ..Call::new("git", &argv)
    };
    // runGitBytes streams the entire index. Never treat a truncated listing as evidence.
    let policy = Policy {
        max_buffer: u64::MAX,
        ..Policy::spawn_sync(Duration::from_secs(60))
    };
    let out = collect(&call, &policy).map_err(|e| {
        io::Error::new(e.kind(), format!("git {args:?} in {}: {e}", root.display()))
    })?;
    let absent = args.first() == Some(&"config") && out.ended == Ended::Exited(1);
    if out.timed_out || out.overflowed || !(out.ended == Ended::Exited(0) || absent) {
        return Err(io::Error::other(format!(
            "git {args:?} in {}: {:?}, timeout={}: {}",
            root.display(),
            out.ended,
            out.timed_out,
            String::from_utf8_lossy(&out.stderr)
        )));
    }
    Ok(out.stdout)
}

/// Git refuses `link/` beyond a symlink. Ask in a scratch worktree holding just
/// the parent ignore files, with the original git dir for info/exclude and config.
pub(super) fn ignored_as_directories(
    root: &Path,
    scratch: &Path,
    paths: &[&str],
) -> io::Result<HashSet<String>> {
    let tree = scratch.join("tree");
    let mut parents = HashSet::new();
    for path in paths {
        for parent in Path::new(path).ancestors().skip(1) {
            if !parents.insert(parent) {
                break;
            }
            std::fs::create_dir_all(tree.join(parent))?;
            let file = parent.join(".gitignore");
            super::links::if_present(std::fs::copy(root.join(&file), tree.join(&file)))?;
        }
    }
    let git_dir = read(root, &["rev-parse", "--absolute-git-dir"])?;
    let dir = OsStr::from_bytes(git_dir.strip_suffix(b"\n").unwrap_or(&git_dir));
    check_ignore(&tree, scratch, paths, Some(dir))
}

/// `squeal-exec` only accepts null stdin. Use a file for the NUL-delimited input
/// to check-ignore so neither argv nor a pipe write can limit a large batch.
pub(super) fn check_ignore(
    root: &Path,
    scratch: &Path,
    paths: &[&str],
    git_dir: Option<&OsStr>,
) -> io::Result<HashSet<String>> {
    if paths.is_empty() {
        return Ok(HashSet::new());
    }
    let input = scratch.join(".git-input");
    let mut file = BufWriter::new(File::create(&input)?);
    for path in paths {
        file.write_all(path.as_bytes())?;
        file.write_all(if git_dir.is_some() { b"/\0" } else { b"\0" })?;
    }
    file.flush()?;
    let mut git = Command::new("git");
    git.current_dir(root)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(File::open(&input)?);
    for name in REPO_ENV {
        git.env_remove(name);
    }
    if let Some(dir) = git_dir {
        git.arg("--git-dir").arg(dir).arg("--work-tree=.");
    }
    git.args(["check-ignore", "-z", "--stdin"]);
    if git_dir.is_some() {
        git.arg("--no-index");
    }
    let output = git.output()?;
    if !matches!(output.status.code(), Some(0 | 1)) {
        let error = String::from_utf8_lossy(&output.stderr);
        // A path Git expressly refuses is unclassifiable, not evidence about the batch.
        if git_dir.is_none() {
            if paths.len() > 1 {
                let (left, right) = paths.split_at(paths.len().div_ceil(2));
                let mut ignored = check_ignore(root, scratch, left, None)?;
                ignored.extend(check_ignore(root, scratch, right, None)?);
                return Ok(ignored);
            }
            if error.contains(&format!("'{}'", paths[0])) {
                return Ok(HashSet::from([paths[0].to_owned()]));
            }
        }
        return Err(io::Error::other(format!(
            "git check-ignore in {}: {error}",
            root.display()
        )));
    }
    Ok(byte_names(&output.stdout)
        .into_iter()
        .filter_map(text_name)
        .map(|p| p.trim_end_matches('/').to_owned())
        .collect())
}
