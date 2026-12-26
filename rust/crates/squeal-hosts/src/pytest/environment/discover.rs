use super::super::{batches::relative, runtime::Scratch};
use super::{Project, optional, resolve};
use crate::process::{
    group::{GroupProcessOptions, start_group},
    pool::{ProcessPoolOptions, run_process_pool},
};
use squeal_worktree::WorktreeEnv;
use std::{
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

#[derive(Debug, PartialEq, Eq)]
pub enum Source {
    Declared,
    Venv,
    Pdm,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Discovery {
    pub source: Source,
    pub env: PathBuf,
    pub python: PathBuf,
}

/// The NotFound payload when no supported environment was discovered.
#[derive(Debug)]
pub struct MissingEnvironment {
    pub command: Option<String>,
    pub note: String,
}

impl std::fmt::Display for MissingEnvironment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.note)
    }
}
impl std::error::Error for MissingEnvironment {}

/// No implicit PATH, VIRTUAL_ENV or parent interpreter. uv sync creates .venv.
pub fn discover(tree: &WorktreeEnv, p: &Project) -> io::Result<Discovery> {
    let cwd = p.directory(tree)?;
    let root = tree.root();
    let target = resolve(&cwd, p.python.as_deref().unwrap_or(".venv"));
    let executable = |source, python: PathBuf| {
        let env = python
            .ancestors()
            .nth(2)
            .ok_or_else(|| io::Error::other("expected <env>/bin/python"))?
            .to_owned();
        Ok(Discovery {
            source,
            env,
            python,
        })
    };
    if p.python.is_some() {
        if target.is_dir() {
            return executable(Source::Declared, target.join("bin/python"));
        }
        if target.try_exists()? {
            return executable(Source::Declared, target);
        }
    } else if target.join("pyvenv.cfg").try_exists()? {
        return executable(Source::Venv, target.join("bin/python"));
    } else if let Some(saved) = optional(&cwd.join(".pdm-python"))? {
        let path = resolve(root, saved.trim());
        if Path::new(saved.trim()).is_absolute() && path.starts_with(root) && path.is_file() {
            return executable(Source::Pdm, path);
        }
    }
    let pdm = cwd.join("pdm.toml");
    let missing = if optional(&pdm)?
        .as_deref()
        .is_some_and(super::toml::disables_venv)
    {
        let location = if cwd == root {
            "the worktree root".into()
        } else {
            relative(root, &cwd)
        };
        MissingEnvironment {
            command: None,
            note: format!(
                concat!(
                    "pytest project {:?}: {} sets `python.use_venv = false`. ",
                    "Squeal does not support PEP 582 (`__pypackages__`), and no supported Python ",
                    "environment was found, so Squeal runs none of its tests and inherits none of ",
                    "their results. Use a project-approved local virtual environment in {}, with ",
                    "the project's test dependencies installed there. Squeal then uses its normal ",
                    "environment checks before running tests or inheriting results."
                ),
                p.name,
                relative(root, &pdm),
                location
            ),
        }
    } else {
        let command = install_command(root, &cwd, &target)?;
        MissingEnvironment {
            note: format!(
                "pytest project {:?}: no Python environment at {}. Run `{command}` in {}",
                p.name,
                target.display(),
                cwd.display()
            ),
            command: Some(command),
        }
    };
    Err(io::Error::new(io::ErrorKind::NotFound, missing))
}

fn install_command(root: &Path, cwd: &Path, target: &Path) -> io::Result<String> {
    let dirs = || cwd.ancestors().take_while(|d| d.starts_with(root));
    for dir in dirs() {
        for (file, cmd) in [
            ("uv.lock", "uv sync"),
            ("poetry.lock", "poetry install"),
            ("pdm.lock", "pdm install"),
        ] {
            if dir.join(file).try_exists()? {
                return Ok(cmd.into());
            }
        }
    }
    let target = if target
        .file_name()
        .is_some_and(|s| s.as_encoded_bytes().starts_with(b"python"))
    {
        target.ancestors().nth(2).unwrap_or(target)
    } else {
        target
    };
    let venv = relative(cwd, target);
    let mut cmd = format!("python -m venv {venv}");
    for dir in dirs() {
        let mut files = vec![];
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.ends_with(".txt") && n.contains("requirements"))
            {
                files.push(format!("-r {}", relative(cwd, &path)));
            }
        }
        if !files.is_empty() {
            files.sort();
            cmd.push_str(&format!(" && {venv}/bin/pip install {}", files.join(" ")));
            break;
        }
    }
    Ok(cmd)
}

#[derive(Clone, Default)]
pub struct Interpreter {
    pub real_path: PathBuf,
    pub version: String,
    pub implementation: String,
    pub cache_tag: String,
    /// The program that gave this answer, None if it is to be asked each time.
    program: Option<Program>,
}

/// What the environment names and the program that it leads to: for each its
/// device, inode, size, and the times of its content and its inode.
type Program = [[i128; 5]; 2];

fn program(python: &Path, real_path: &Path) -> Option<Program> {
    let ns = |s: i64, ns: i64| i128::from(s) * 1_000_000_000 + i128::from(ns);
    let file = |m: fs::Metadata| {
        [
            m.dev().into(),
            m.ino().into(),
            m.size().into(),
            ns(m.mtime(), m.mtime_nsec()),
            ns(m.ctime(), m.ctime_nsec()),
        ]
    };
    Some([
        file(fs::symlink_metadata(python).ok()?),
        file(fs::metadata(real_path).ok()?),
    ])
}

/// Its fourth word names the file that runs, by device and inode. What Python
/// calls sys.executable is only the name it was started by, and a shim can pass
/// its own. None without /proc, so macOS is asked each time, and None with a
/// shared libpython: the answer is of the library, which our file does not name.
const QUERY: &str = r#"
import sys, json, os
try:
    own = os.stat("/proc/self/exe")
    own = "%d:%d" % (own.st_dev, own.st_ino)
    with open("/proc/self/maps", "rb") as maps:
        if b"/libpy" in maps.read():
            own = None
except OSError:
    own = None
print(json.dumps([sys.version, sys.implementation.name, sys.implementation.cache_tag, own]))
"#;

/// 007 D2: asked once, and again when the program or its environment changes. `known` is
/// an earlier answer of the same worktree.
pub(super) fn query(
    tree: &WorktreeEnv,
    python: &Path,
    known: Option<&Interpreter>,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> io::Result<Interpreter> {
    let asked = python.canonicalize().ok();
    let before = asked.as_deref().and_then(|real| program(python, real));
    if let Some(known) = known
        && before.is_some()
        && known.program == before
        && asked.as_ref() == Some(&known.real_path)
    {
        return Ok(known.clone());
    }
    let scratch = Scratch::new(tree)?;
    let mut opts =
        GroupProcessOptions::new(tree, python, scratch.0.join("out"), scratch.0.join("err"));
    opts.env.clear();
    opts.args = ["-I", "-S", "-c", QUERY].map(Into::into).into();
    let result = run_process_pool(
        &[()],
        &ProcessPoolOptions {
            timeout_ms: Some(30_000),
            cancel,
            kill_grace_ms: 50,
            ..Default::default()
        },
        |_, _| start_group(&opts),
    );
    let bad = || io::Error::other(format!("cannot query {}: {result:?}", python.display()));
    if result.expired
        || !result
            .units
            .first()
            .is_some_and(|u| u.exit.code == Some(0) && u.exit.error.is_none())
    {
        return Err(bad());
    }
    scratch.check()?;
    let stdout = fs::read_to_string(opts.stdout)?;
    let value = squeal_json::parse(stdout.trim().lines().next_back().unwrap_or_default())
        .map_err(|_| bad())?;
    let part = |i: usize| value[i].as_str().map(str::to_owned).ok_or_else(bad);
    let real_path = python.canonicalize()?;
    // Only if this very file answered: what a script or a shim starts can
    // change while its own file does not. Nor if it was replaced meanwhile.
    let program = before.filter(|b| {
        let [_, [dev, ino, ..]] = b;
        value[3].as_str() == Some(&format!("{dev}:{ino}"))
            && self::program(python, &real_path).as_ref() == Some(b)
    });
    Ok(Interpreter {
        real_path,
        program,
        version: part(0)?,
        implementation: part(1)?,
        cache_tag: part(2)?,
    })
}
