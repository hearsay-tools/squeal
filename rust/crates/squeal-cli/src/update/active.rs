//! The process table, not a registry or cwd, defines the cutover. A command
//! line is evidence for the warning, never authority to signal a process.
use super::{Io, Paths, Result, variable};
use squeal_daemon::{
    scratch::Scratch,
    socket::{self, Request},
};
use squeal_presence::host::{home_dir, uid};
use squeal_ps::{
    PsSource,
    model::{reads::NODE_COMMS, store_processes::is_script},
};
use squeal_store::layout;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind {
    Ts,
    Native,
    Store,
}
impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Ts => "TS daemon",
            Self::Store => "TS store process",
            Self::Native => "native clone daemon",
        }
    }
}
#[derive(Debug, PartialEq)]
pub(super) struct Active {
    pub kind: Kind,
    pub pid: i64,
    pub ticks: f64,
    pub root: PathBuf,
    pub common: PathBuf,
    pub endpoint: PathBuf,
    pub incarnation: Option<String>,
    roots: Vec<PathBuf>,
}

fn command(args: &[String]) -> Option<(Kind, PathBuf)> {
    let (kind, start) = match args.get(1)?.as_str() {
        "--serve-live" | "--serve-live-inherited" => (Kind::Native, 2),
        "daemon" if Path::new(&args[0]).ends_with("squeal") => (Kind::Native, 2),
        _ => args.windows(2).enumerate().skip(1).find_map(|(at, pair)| {
            if !is_script(&pair[0]) && !Path::new(&pair[0]).ends_with("dist/cli/index.js") {
                return None;
            }
            let kind = match pair[1].as_str() {
                "daemon" => Kind::Ts,
                "store-process" => Kind::Store,
                _ => return None,
            };
            Some((kind, at + 2))
        })?,
    };
    // Darwin ps joins argv with spaces. Roots precede any option suffix.
    let words = args.get(start..)?;
    let end = words
        .iter()
        .position(|v| matches!(v.as_str(), "--store" | "--await-lock"))
        .unwrap_or(words.len());
    let path = PathBuf::from(words[..end].join(" "));
    Some((kind, path))
}

pub(super) struct Host {
    pub ps: Box<dyn PsSource>,
    runtime: Option<PathBuf>,
    private_home: Option<PathBuf>,
}
impl Host {
    pub fn new(io: &Io<'_>, paths: &Paths) -> Result<Self> {
        let runtime = variable(io, "XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute());
        // A sandbox HOME with its own XDG runtime is a separate installation.
        // Never stop the login user's daemons from such a sandbox.
        let private_home =
            (runtime.is_some() && paths.home != Path::new(&home_dir())).then(|| paths.home.clone());
        Ok(Self {
            ps: squeal_ps::host_source().ok_or("process inspection unavailable")?,
            runtime,
            private_home,
        })
    }
    fn endpoint(&self, kind: Kind, path: &Path) -> PathBuf {
        let id = layout::worktree_id_of_real_path(&path.to_string_lossy());
        let prefix = match kind {
            Kind::Ts => "",
            Kind::Store => "code-",
            Kind::Native => "",
        };
        let name = format!("squeal-{prefix}{id}.sock");
        self.runtime
            .as_ref()
            .map(|dir| {
                if kind == Kind::Native {
                    dir.join("squeal")
                } else {
                    dir.clone()
                }
            })
            .map(|dir| dir.join(&name))
            .filter(|p| p.as_os_str().len() < 104)
            .unwrap_or_else(|| PathBuf::from(format!("/tmp/squeal-{}", uid())).join(name))
    }
    // A renamed Node need not have a known comm. Check this PID's open lock
    // where available, or its expected endpoint on hosts without fd listings.
    fn writer(&self, pid: f64, kind: Kind, root: &Path, endpoint: &Path) -> bool {
        let Some(open) = self.ps.fds(pid) else {
            return endpoint.exists();
        };
        let lock = match kind {
            Kind::Ts => {
                let id = layout::worktree_id_of_real_path(&root.to_string_lossy());
                PathBuf::from(format!("squeal/locks/{id}.sqlite"))
            }
            Kind::Store => root.join("squeal/locks/store-code.sqlite"),
            Kind::Native => return false,
        };
        open.iter().any(|fd| Path::new(fd).ends_with(&lock))
    }
    pub fn discover(&self) -> Result<Vec<Active>> {
        let table = self.ps.process_table(None, None)?;
        if !table.contains(f64::from(std::process::id())) {
            return Err("cannot inspect host processes".into());
        }
        let mut list = Vec::new();
        for row in table.iter().filter(|r| r.uid == Some(f64::from(uid()))) {
            let node = NODE_COMMS.iter().any(|name| row.comm == *name);
            let Some(args) = self.ps.cmdline(row.pid) else {
                continue;
            };
            let Some((kind, mut path)) = command(&args) else {
                continue;
            };
            if !path.is_absolute() {
                #[cfg(target_os = "linux")]
                {
                    path = fs::read_link(format!("/proc/{}/cwd", row.pid))?
                        .join(path)
                        .canonicalize()?;
                }
                #[cfg(not(target_os = "linux"))]
                return Err(format!("cannot resolve daemon root for pid {}", row.pid).into());
            }
            if kind == Kind::Native && !path.ends_with(".git") {
                path = layout::resolve_common_dir(&path)?.ok_or("missing clone")?;
            }
            let endpoint = self.endpoint(kind, &path);
            if self
                .private_home
                .as_ref()
                .is_some_and(|home| !path.starts_with(home))
                && !(endpoint.starts_with(self.runtime.as_ref().unwrap()) && endpoint.exists())
            {
                continue;
            }
            if kind != Kind::Native && !node && !self.writer(row.pid, kind, &path, &endpoint) {
                continue;
            }
            let common = if kind == Kind::Ts {
                layout::resolve_common_dir(&path)?
                    .ok_or_else(|| format!("cannot find clone for {}", path.display()))?
            } else {
                path.clone()
            };
            let mut item = Active {
                kind,
                pid: row.pid as i64,
                ticks: row.start_ticks,
                root: path,
                common,
                endpoint,
                incarnation: None,
                roots: vec![],
            };
            if kind == Kind::Native && item.endpoint.exists() {
                item.inspect()?;
            }
            list.push(item);
        }
        list.sort_by_key(|p| (p.kind, p.pid));
        Ok(list)
    }
}

impl Active {
    pub fn print(&self, io: &mut Io<'_>) -> Result<()> {
        for path in std::iter::once(&self.root).chain(&self.roots) {
            writeln!(
                io.stdout,
                "  {} PID {}: {}",
                self.kind.name(),
                self.pid,
                path.display()
            )?;
        }
        Ok(())
    }
    pub fn scratch(&self) -> Result<Scratch> {
        if !self.endpoint.try_exists()? {
            return Err(format!("missing native socket for PID {}", self.pid).into());
        }
        let runtime = self
            .endpoint
            .parent()
            .filter(|p| p.ends_with("squeal"))
            .and_then(Path::parent)
            .map(Path::to_owned);
        let scratch =
            Scratch::open_live_in(self.common.parent().ok_or("missing clone root")?, runtime)?;
        if scratch.common_dir() != self.common
            || scratch.socket()?.canonicalize()? != self.endpoint.canonicalize()?
        {
            return Err("native clone changed".into());
        }
        Ok(scratch)
    }
    fn inspect(&mut self) -> Result<()> {
        let s = self.scratch()?;
        let end = Instant::now() + Duration::from_secs(2);
        let owner = socket::ping(&s, end)?;
        let stats = socket::call(&s, &owner, &Request::Stats, end)?
            .map_err(|why| format!("native stats refused: {why:?}"))?;
        if stats["pid"] != self.pid {
            return Err("native daemon PID changed".into());
        }
        self.incarnation = Some(owner.incarnation);
        // Stats exposes worktree IDs, not paths. Resolve them without opening
        // SQLite (even a read connection can create -shm on --check).
        let mut candidates = vec![self.common.parent().unwrap().to_owned()];
        let dir = self.common.join("worktrees");
        if dir.try_exists()? {
            for entry in fs::read_dir(dir)? {
                let file = entry?.path().join("gitdir");
                if let Ok(text) = fs::read_to_string(file)
                    && let Some(root) = Path::new(text.trim_end()).parent()
                {
                    candidates.push(root.into());
                }
            }
        }
        for row in stats["roots"]
            .as_array()
            .ok_or("missing worktree inventory")?
        {
            let path = candidates
                .iter()
                .find(|p| {
                    row["worktree"]
                        == layout::worktree_id_of_real_path(&p.to_string_lossy()).as_str()
                })
                .ok_or("cannot locate registered worktree")?;
            self.roots.push(path.clone());
        }
        self.roots.sort();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Kind, command};

    #[test]
    fn node_script_roles_are_not_native_even_for_the_global_bin() {
        for script in [
            "squeal.mjs",
            "/plugin/dist/cli/squeal.mjs",
            "/repo/squeal/dist/cli/index.js",
            "/checkout/dist/cli/index.js",
            "dist/cli/index.js",
            "/usr/bin/squeal",
            "squeal",
        ] {
            for node in ["node", "/bin/node22"] {
                for (role, kind, flag, value) in [
                    ("daemon", Kind::Ts, "--await-lock", "10"),
                    ("store-process", Kind::Store, "--store", "code"),
                ] {
                    let args = [node, script, role, "/work tree", flag, value];
                    assert_eq!(
                        command(&args.map(String::from)),
                        Some((kind, "/work tree".into())),
                        "{args:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn native_roles_and_unrelated_commands() {
        let args = ["node22", "--no-warnings", "squeal", "daemon", "/repo"].map(String::from);
        assert_eq!(command(&args), Some((Kind::Ts, "/repo".into())));
        for role in ["daemon", "--serve-live", "--serve-live-inherited"] {
            let args = ["/bin/squeal", role, "/repo/.git"].map(String::from);
            assert_eq!(command(&args), Some((Kind::Native, "/repo/.git".into())));
        }
        for args in [
            ["node", "other-squeal", "daemon", "/repo"],
            ["node", "/other/cli/index.js", "daemon", "/repo"],
            ["node", "/notdist/cli/index.js", "store-process", "/repo"],
            ["node", "squeal.mjs", "status", "/repo"],
            ["node", "squeal", "--serve-live", "/repo"],
            ["squeal", "store-process", "/repo", "--store"],
        ] {
            assert_eq!(command(&args.map(String::from)), None, "{args:?}");
        }
    }
}
