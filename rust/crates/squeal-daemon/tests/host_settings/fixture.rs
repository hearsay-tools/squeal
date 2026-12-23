//! Private directories and git layouts for the settings tests.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use squeal_daemon::host_pool::settings::{HostSettings, Inputs, host_env, resolve};

/// A private directory, removed on drop; its path is real.
pub struct Tmp(pub PathBuf);

impl Tmp {
    pub fn new(name: &str) -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("sq-hs-{name}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(fs::canonicalize(dir).unwrap())
    }

    pub fn path(&self, rel: &str) -> PathBuf {
        self.0.join(rel)
    }

    /// Writes `text` to `rel`, making its parents.
    pub fn write(&self, rel: &str, text: &str) -> PathBuf {
        let path = self.path(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }

    /// Runs git in `rel` with a private HOME and no system config.
    pub fn git(&self, rel: &str, args: &[&str]) {
        let dir = self.path(rel);
        fs::create_dir_all(&dir).unwrap();
        let home = self.path("git-home");
        fs::create_dir_all(&home).unwrap();
        let out = Command::new("git")
            .current_dir(&dir)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("HOME", &home)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "init.defaultBranch=main",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A worktree to resolve: its root and common dir.
#[derive(Clone, Debug)]
pub struct Tree {
    pub root: PathBuf,
    pub common: PathBuf,
}

/// Every layout `repositoryRootOf` tells apart, made with real git.
pub struct Layouts {
    pub tmp: Tmp,
}

impl Layouts {
    pub fn new(name: &str) -> Self {
        let tmp = Tmp::new(name);
        tmp.git("main", &["init", "-q"]);
        tmp.git("main", &["commit", "-q", "--allow-empty", "-m", "x"]);
        tmp.git("main", &["worktree", "add", "-q", "../linked"]);
        tmp.git(".", &["clone", "-q", "--bare", "main", "bare.git"]);
        tmp.git("bare.git", &["worktree", "add", "-q", "../bare-wt"]);
        tmp.git(
            ".",
            &["init", "-q", "--separate-git-dir=sep.git", "sep-main"],
        );
        tmp.git("sep-main", &["commit", "-q", "--allow-empty", "-m", "x"]);
        tmp.git("sep-main", &["worktree", "add", "-q", "../sep-linked"]);
        // A submodule's layout: its git dir under the superproject's, `core.worktree` back.
        tmp.git("super", &["init", "-q"]);
        fs::create_dir_all(tmp.path("super/.git/modules")).unwrap();
        tmp.git(
            "super",
            &["init", "-q", "--separate-git-dir=.git/modules/m", "m"],
        );
        tmp.git("super/m", &["config", "core.worktree", "../../../m"]);
        tmp.git("super/m", &["commit", "-q", "--allow-empty", "-m", "x"]);
        tmp.git("super/m", &["worktree", "add", "-q", "../../sub-linked"]);
        Self { tmp }
    }

    fn tree(&self, root: &str, common: &str) -> Tree {
        Tree {
            root: self.tmp.path(root),
            common: fs::canonicalize(self.tmp.path(common)).unwrap(),
        }
    }

    pub fn main(&self) -> Tree {
        self.tree("main", "main/.git")
    }
    pub fn linked(&self) -> Tree {
        self.tree("linked", "main/.git")
    }
    pub fn bare(&self) -> Tree {
        self.tree("bare-wt", "bare.git")
    }
    pub fn separate(&self) -> Tree {
        self.tree("sep-main", "sep.git")
    }
    pub fn separate_linked(&self) -> Tree {
        self.tree("sep-linked", "sep.git")
    }
    pub fn submodule(&self) -> Tree {
        self.tree("super/m", "super/.git/modules/m")
    }
    pub fn submodule_linked(&self) -> Tree {
        self.tree("sub-linked", "super/.git/modules/m")
    }
}

/// Makes a FIFO at `path` with mode 0600 and no writer. It runs `mkfifo(1)` because rustix has no
/// `mknodat` on macOS.
pub fn fifo(path: &Path) {
    let out = Command::new("mkfifo")
        .args(["-m", "600"])
        .arg(path)
        .output()
        .expect("could not run mkfifo");
    assert!(
        out.status.success(),
        "mkfifo {} failed ({}): {}",
        path.display(),
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let meta = fs::symlink_metadata(path).unwrap();
    assert!(meta.file_type().is_fifo(), "{} is a FIFO", path.display());
    assert_eq!(
        meta.permissions().mode() & 0o7777,
        0o600,
        "{}",
        path.display()
    );
}

/// A worktree environment: its variables and the home that stands in for an unset HOME.
pub struct Env {
    pub vars: BTreeMap<OsString, OsString>,
    pub home: PathBuf,
}

impl Env {
    pub fn new(home: &Path) -> Self {
        Self {
            vars: BTreeMap::new(),
            home: home.to_owned(),
        }
    }
    pub fn set(mut self, name: &str, value: &str) -> Self {
        self.vars.insert(name.into(), value.into());
        self
    }
}

pub fn settings(tree: &Tree, env: &Env, cpus: usize) -> HostSettings {
    try_settings(tree, env, cpus).unwrap_or_else(|e| panic!("refused: {e}"))
}

/// `resolve` as is: a refusal is the error.
pub fn try_settings(tree: &Tree, env: &Env, cpus: usize) -> std::io::Result<HostSettings> {
    let host = host_env(&env.vars, &env.home);
    resolve(&Inputs {
        worktree_id: "wt-1",
        root: &tree.root,
        common_dir: &tree.common,
        env: &host,
        cpus,
    })
}
