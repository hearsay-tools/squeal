//! One registration's inputs for native children, git and the Node host (032 D14).
mod pin;
mod probe;
pub use pin::{NodeLaunch, PinnedNode, UnpinnedReason};

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// No implicit cwd, temp directory, home directory, executable or environment.
/// Deliberately not Debug: registrations can contain sensitive variables.
pub struct WorktreeEnv {
    root: PathBuf,
    temp: PathBuf,
    git: PathBuf,
    session_node: Option<PathBuf>,
    vars: BTreeMap<OsString, OsString>,
    versions: probe::Versions,
}

impl WorktreeEnv {
    /// Register without starting anything. `vars` replaces the daemon's environment.
    pub fn new(
        root: PathBuf,
        temp: PathBuf,
        home_fallback: PathBuf,
        git: PathBuf,
        session_node: Option<PathBuf>,
        mut vars: BTreeMap<OsString, OsString>,
    ) -> io::Result<Self> {
        for path in [&root, &temp, &home_fallback, &git]
            .into_iter()
            .chain(&session_node)
        {
            absolute(path)?;
        }
        // An '=' in a supplied name would create a different variable at exec.
        if vars.iter().any(|(name, value)| {
            name.as_bytes().iter().any(|&b| b == 0 || b == b'=') || value.as_bytes().contains(&0)
        }) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid environment entry",
            ));
        }
        let home = vars.entry("HOME".into()).or_insert(home_fallback.into());
        absolute(Path::new(home))?;
        vars.insert("PWD".into(), root.clone().into());
        for key in ["TMPDIR", "TEMP", "TMP"] {
            vars.insert(key.into(), temp.clone().into());
        }
        Ok(Self {
            root,
            temp,
            git,
            session_node,
            vars,
            versions: Default::default(),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn temp(&self) -> &Path {
        &self.temp
    }
    pub fn home(&self) -> &Path {
        Path::new(&self.vars[OsStr::new("HOME")])
    }
    pub fn git(&self) -> &Path {
        &self.git
    }
    pub fn session_node(&self) -> Option<&Path> {
        self.session_node.as_deref()
    }
    pub fn vars(&self) -> &BTreeMap<OsString, OsString> {
        &self.vars
    }

    /// Configure only. The caller owns stdio, deadline and lifecycle.
    pub fn command(&self, program: &Path) -> io::Result<Command> {
        absolute(program)?;
        let mut command = Command::new(program);
        command.current_dir(&self.root).env_clear().envs(&self.vars);
        Ok(command)
    }
}

fn absolute(path: &Path) -> io::Result<()> {
    if path.is_absolute() && !path.as_os_str().as_bytes().contains(&0) {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("expected absolute path: {}", path.display()),
        ))
    }
}

/// `pathFirst` (018 D18). Preserve the original PATH bytes, including empty components.
pub fn path_first(binary: &Path, path: Option<&OsStr>) -> io::Result<OsString> {
    absolute(binary)?;
    let dir = binary
        .parent()
        .filter(|dir| !dir.as_os_str().as_bytes().contains(&b':'))
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "Node directory cannot be put on PATH",
            )
        })?;
    let mut result = dir.as_os_str().to_owned();
    if let Some(path) = path.filter(|p| !p.is_empty()) {
        result.push(":");
        result.push(path);
    }
    Ok(result)
}
