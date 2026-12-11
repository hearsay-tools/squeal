//! The git layout of a worktree, read from the filesystem without spawning git, as
//! `src/core/fs/git-layout.ts` reads it; the store paths and the worktree and clone ids.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use sha2::{Digest, Sha256};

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
    let commondir = fs::read_to_string(&commondir_file)?;
    let commondir = Path::new(commondir.trim_matches(is_js_space));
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
    sha256_prefix(real_path)
}

/// The id of the worktree at `root`, over its real path. Fails when `root` does not exist.
pub fn worktree_id_for(root: &Path) -> io::Result<String> {
    let real = fs::canonicalize(root)?;
    // Node gives a real path as a string decoded as UTF-8; invalid bytes become U+FFFD.
    Ok(worktree_id_of_real_path(&real.to_string_lossy()))
}

/// The id of a clone: the first 16 hex characters of sha256 over its common dir (`cloneIdOf`).
pub fn clone_id_of(common_dir: &str) -> String {
    sha256_prefix(common_dir)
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

fn sha256_prefix(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    digest[..8]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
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
    let text = fs::read_to_string(&path)?;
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
        .map(|rest| rest.trim_matches(is_js_space))
        .find(|dir| !dir.is_empty())
}

/// JavaScript's `\s`: U+FEFF and the Unicode spaces, not U+0085.
fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

fn lstat(path: &Path) -> io::Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(stat) => Ok(Some(stat)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// `path` with `.` and `..` resolved by text, as Node's `path.resolve` does, symlinks untouched.
fn normalize(path: &Path) -> PathBuf {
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
