//! The git layout of a worktree, read from the filesystem without spawning git, as
//! `src/core/fs/git-layout.ts` reads it; the store paths and the worktree and clone ids.
//! The ids' hashing is `squeal_keys::files`' (review wave 1 N1): this module resolves the paths
//! and hands them over.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use squeal_keys::js::{is_js_whitespace, js_trim};

mod repository;
pub use repository::{core_worktree_named, git_dir_named};

/// The nearest ancestor of `path` (or `path` itself) with a `.git` entry, after resolving
/// `path`'s symlinks when it exists. `None` outside any worktree. `path` is absolute.
pub fn find_worktree_root(path: &Path) -> Option<PathBuf> {
    let mut dir = normalize(path);
    if dir.exists()
        && let Ok(real) = fs::canonicalize(&dir)
    {
        dir = real;
    }
    loop {
        if dir.join(".git").exists() {
            return Some(dir);
        }
        if !dir.pop() {
            return None;
        }
    }
}

/// The git common dir of the worktree at `root`: `<root>/.git` when it is a directory, else the
/// `gitdir:` its `.git` file names and then that dir's `commondir`. A gitdir without `commondir`
/// (a submodule) is its own common dir. Real paths. `Ok(None)` without a usable `.git` entry.
pub fn resolve_common_dir(root: &Path) -> io::Result<Option<PathBuf>> {
    let Some(entry) = dot_git(root)? else {
        return Ok(None);
    };
    if !entry.is_file {
        return fs::canonicalize(&entry.git_dir).map(Some);
    }
    if lstat(&entry.git_dir)?.is_none() {
        return Ok(None);
    }
    let commondir_file = entry.git_dir.join("commondir");
    if lstat(&commondir_file)?.is_none() {
        return fs::canonicalize(&entry.git_dir).map(Some);
    }
    let commondir = read_text(&commondir_file)?;
    let commondir = Path::new(js_trim(&commondir));
    // As `isAbsolute(c) ? c : resolve(gitDir, c)`: an absolute one is taken as written.
    let common = if commondir.is_absolute() {
        commondir.to_owned()
    } else {
        normalize(&entry.git_dir.join(commondir))
    };
    if lstat(&common)?.is_none() {
        return Ok(None);
    }
    fs::canonicalize(&common).map(Some)
}

/// The id of a worktree whose real path is `real_path`: the first 16 hex characters of sha256
/// over its UTF-8 text (`worktreeIdOfRealPath`).
pub fn worktree_id_of_real_path(real_path: &str) -> String {
    squeal_keys::files::worktree_id(real_path)
}

/// The id of the worktree at `root`, over its real path. Fails when `root` does not exist.
pub fn worktree_id_for(root: &Path) -> io::Result<String> {
    let real = fs::canonicalize(root)?;
    // Node gives a real path as a string decoded as UTF-8; invalid bytes become U+FFFD.
    Ok(worktree_id_of_real_path(&real.to_string_lossy()))
}

/// The id of a clone: the first 16 hex characters of sha256 over its common dir (`cloneIdOf`).
pub fn clone_id_of(common_dir: &str) -> String {
    squeal_keys::files::clone_id(common_dir)
}

/// The store files of a clone, under `<common-dir>/squeal/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorePaths {
    pub dir: PathBuf,
    pub store: PathBuf,
    pub code: PathBuf,
    pub lint: PathBuf,
}

impl StorePaths {
    pub fn of(common_dir: &Path) -> Self {
        let dir = common_dir.join("squeal");
        Self {
            store: dir.join("store.sqlite"),
            code: dir.join("code.sqlite"),
            lint: dir.join("lint.sqlite"),
            dir,
        }
    }

    pub fn path(&self, kind: crate::StoreKind) -> &Path {
        match kind {
            crate::StoreKind::Main => &self.store,
            crate::StoreKind::Code => &self.code,
            crate::StoreKind::Lint => &self.lint,
        }
    }
}

/// `gitDirOf`: `<root>/.git` when it is a directory, else the `gitdir:` its `.git` file names,
/// resolved against `root` by text. `Ok(None)` without a `.git` directory or a `.git` file with a
/// `gitdir:` line; the target is not checked to exist. A `.git` that exists and cannot be read is
/// an error, as TypeScript throws.
pub fn git_dir_of(root: &Path) -> io::Result<Option<PathBuf>> {
    Ok(dot_git(root)?.map(|entry| entry.git_dir))
}

/// `<root>/.git` read once: the git dir it names and whether it was a `.git` file.
struct DotGit {
    git_dir: PathBuf,
    is_file: bool,
}

fn dot_git(root: &Path) -> io::Result<Option<DotGit>> {
    let path = root.join(".git");
    let Some(stat) = lstat(&path)? else {
        return Ok(None);
    };
    if stat.is_dir() {
        return Ok(Some(DotGit {
            git_dir: path,
            is_file: false,
        }));
    }
    if !stat.is_file() {
        return Ok(None);
    }
    let text = read_text(&path)?;
    Ok(gitdir_line(&text).map(|dir| DotGit {
        git_dir: normalize(&root.join(dir)),
        is_file: true,
    }))
}

/// The path of the first `gitdir:` line, trimmed of JavaScript whitespace, as
/// `/^gitdir:\s*(.+?)\s*$/m` captures it for every line git writes.
fn gitdir_line(text: &str) -> Option<&str> {
    text.split(['\n', '\r', '\u{2028}', '\u{2029}'])
        .filter_map(|line| line.strip_prefix("gitdir:"))
        .map(|rest| rest.trim_matches(is_js_whitespace))
        .find(|dir| !dir.is_empty())
}

/// `readFileSync(path, "utf8")`: invalid UTF-8 becomes U+FFFD.
fn read_text(path: &Path) -> io::Result<String> {
    Ok(String::from_utf8_lossy(&fs::read(path)?).into_owned())
}

/// `lstatOrNull`: `None` where `isMissing` holds (`ENOENT`, `ENOTDIR`, `EISDIR`).
fn lstat(path: &Path) -> io::Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(stat) => Ok(Some(stat)),
        Err(error) if is_missing(&error) => Ok(None),
        Err(error) => Err(error),
    }
}

/// `isMissing` (`src/core/fs/errors.ts`): the path or a parent is gone, a parent is a file, or a
/// read hit a directory.
pub fn is_missing(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory | io::ErrorKind::IsADirectory
    )
}

/// `path` with `.` and `..` resolved by text, as Node's `path.resolve` and `path.join` do,
/// symlinks untouched.
pub fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}
