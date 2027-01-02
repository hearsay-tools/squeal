//! The process table, not a registry or cwd, defines the cutover. A command
//! line is evidence for the warning, never authority to signal a process.
mod place;
mod recorded;

use super::{Io, Paths, Result, container, variable};
pub(super) use place::absent;
use squeal_daemon::{
    scratch::Scratch,
    socket::{self, Request},
};
use squeal_presence::host::{home_dir, uid};
use squeal_ps::{
    ProcessRow, PsSource,
    model::{reads::NODE_COMMS, store_processes::is_script},
};
use squeal_store::layout;
use std::{
    fs,
    io::Read,
    os::unix::fs::{FileTypeExt, OpenOptionsExt, PermissionsExt},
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
    pub(super) fn name(self) -> &'static str {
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
    /// The container it runs in. Such a daemon is never stopped (032-876).
    pub container: Option<String>,
    /// Its clone was deleted (032-1224): no store to flush, no lock to take.
    pub deleted: bool,
    roots: Vec<Root>,
}
const DELETED: &str = " (deleted)";
/// One Stats registration, pinned whole so that a changed token, phase or
/// classification between discovery and confirmation refuses the cutover.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Root {
    path: PathBuf,
    worktree: String,
    phase: String,
    registration: Option<String>,
    /// Absent from Git and named by its hash-proven store row (032-427).
    removed: bool,
}

// Darwin ps splits both the launcher and the root at spaces. A later
// `squeal daemon` may instead be a Node script, so retain its whole prefix.
fn command(args: &[String]) -> Option<(Kind, usize)> {
    args.windows(2).enumerate().find_map(|(i, pair)| {
        let launcher = Path::new(&pair[0]);
        let script = || is_script(&pair[0]) || launcher.ends_with("dist/cli/index.js");
        let kind = match pair[1].as_str() {
            // Live children use current_exe(), even when the binary was renamed.
            "--serve-live" | "--serve-live-inherited" => Kind::Native,
            "daemon" if launcher.ends_with("squeal") => Kind::Native,
            "daemon" if script() => Kind::Ts,
            "store-process" if script() => Kind::Store,
            _ => return None,
        };
        Some((kind, i + 1))
    })
}

pub(super) fn none_in_a_container(list: &[Active]) -> Result<()> {
    let kept = list.iter().filter(|p| p.container.is_some());
    let lines: String = kept.map(|p| format!("\n  {}", p.line())).collect();
    if lines.is_empty() {
        return Ok(());
    }
    Err(format!("Squeal does not stop a daemon in a container:{lines}\nIt uses this installation or a repository of this machine, or Squeal cannot tell. Run `squeal stop` there, then retry. Nothing changed.").into())
}

/// What a daemon runs: its script, or the program itself.
fn program(pid: i64, args: &[String], at: usize) -> Result<PathBuf> {
    if at > 1 {
        return Ok(args[at - 1].as_str().into());
    }
    let exe = match fs::read_link(format!("/proc/{pid}/exe")) {
        Err(e) if container::hidden(&e) => args[0].as_str().into(),
        exe => exe?,
    };
    let gone = exe.to_str().and_then(|p| p.strip_suffix(" (deleted)"));
    Ok(gone.map_or(exe.clone(), PathBuf::from))
}

fn binary(prefix: &[String]) -> bool {
    if !Path::new(&prefix[0]).is_absolute() {
        return false;
    }
    let path = prefix.join(" ");
    // Never block on a FIFO named by an unrelated process's argv.
    let mut magic = [0; 2];
    fs::metadata(&path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        && fs::File::options()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(path)
            .and_then(|mut file| file.read_exact(&mut magic))
            .is_ok()
        && magic != *b"#!"
}

pub(super) struct Host {
    pub ps: Box<dyn PsSource>,
    pub entries: container::Entries,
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
            entries: container::Entries::installed(paths, io)?,
            ps: squeal_ps::host_source().ok_or("process inspection unavailable")?,
            runtime,
            private_home,
        })
    }
    pub(super) fn endpoint(&self, kind: Kind, path: &Path) -> PathBuf {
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
    // A Node process name cannot prove ownership. Prefer this PID's lock;
    // without fd listings, require the TS socket or PID-pinned native Stats.
    fn writer(&self, pid: f64, kind: Kind, root: &Path, endpoint: &Path) -> bool {
        // A process always has open files. None: it is hidden from us.
        let open = self.ps.fds(pid).filter(|open| !open.is_empty());
        let Some(open) = open else {
            return kind != Kind::Native
                && endpoint
                    .symlink_metadata()
                    .is_ok_and(|m| m.file_type().is_socket());
        };
        let lock = match kind {
            Kind::Ts => place::lock(kind, root),
            _ => root.join(place::lock(kind, root)),
        };
        open.iter()
            .any(|fd| Path::new(place::name(fd).0).ends_with(&lock))
    }
    fn in_scope(&self, path: &Path, endpoint: &Path) -> bool {
        self.private_home
            .as_ref()
            .is_none_or(|home| path.starts_with(home))
            || self
                .runtime
                .as_ref()
                .is_some_and(|run| endpoint.starts_with(run) && endpoint.exists())
    }

    fn native(
        &self,
        row: &ProcessRow,
        path: &Path,
        prefix: Option<&[String]>,
    ) -> Result<Option<Active>> {
        let known = if path.ends_with(".git") {
            Some(path.to_owned())
        } else {
            common_of(path)?
        };
        // Another installation's daemon holds nothing up here, wherever its
        // clone is now.
        if let Some(common) = &known
            && !self.in_scope(common, &self.endpoint(Kind::Native, common))
        {
            return Ok(None);
        }
        let place = || self.place(row.pid, Kind::Native, path, known.as_deref());
        let Some(now) = place()? else {
            if prefix.is_some() {
                return Ok(None);
            }
            return Err(format!("cannot find clone for {}", path.display()).into());
        };
        let place::Place {
            common,
            deleted,
            held,
        } = now;
        let endpoint = self.endpoint(Kind::Native, &common);
        if !self.in_scope(&common, &endpoint) {
            return Ok(None);
        }
        let mut item = Active::new(row, Kind::Native, common.clone(), common, endpoint);
        // A socket alone may belong to a different PID in this clone. Keep
        // the inspected inventory only on a match, and never probe twice.
        item.deleted = deleted;
        let mut inspection = (!deleted && item.endpoint.exists()).then(|| item.inspect());
        if let Some(Err(_)) = inspection
            && place()?.is_some_and(|now| now.deleted)
        {
            (inspection, item.deleted) = (None, true);
            item.roots.clear();
        }
        if let Some(prefix) = prefix
            && item.incarnation.is_none()
        {
            // Before bind there is no Stats reply. Require executable or
            // lifetime-lock evidence rather than the script name alone.
            if NODE_COMMS.iter().any(|name| row.comm == *name)
                || !(binary(prefix)
                    || self.writer(row.pid, Kind::Native, &item.common, &item.endpoint)
                    || held)
            {
                return Ok(None);
            }
        }
        if let Some(Err(e)) = inspection {
            let main = item.common.parent().unwrap_or(&item.common);
            let named = e.to_string().contains(&*main.to_string_lossy());
            return Err(if named { e } else { item.because(e) });
        }
        Ok(Some(item))
    }

    pub fn discover(&self) -> Result<Vec<Active>> {
        Ok(self.census()?.0)
    }
    /// The daemons, and the worktree of each TS daemon by its command line
    /// alone: one that has no lock yet is in the second list only.
    pub(super) fn census(&self) -> Result<(Vec<Active>, Vec<PathBuf>)> {
        let table = self.ps.process_table(None, None)?;
        if !table.contains(f64::from(std::process::id())) {
            return Err("cannot inspect host processes".into());
        }
        let (mut list, mut named) = (Vec::new(), Vec::new());
        for row in table.iter().filter(|r| r.uid == Some(f64::from(uid()))) {
            let Some(args) = self.ps.cmdline(row.pid) else {
                continue;
            };
            let Some((mut kind, at)) = command(&args) else {
                continue;
            };
            let pid = row.pid as i64;
            // One that ends meanwhile stays in the table until its parent has
            // seen that, without a command.
            let ended = || self.ps.cmdline(row.pid).as_ref() != Some(&args);
            let container = match container::of(pid) {
                Err(_) if ended() => continue,
                known => known?,
            };
            let words = &args[at + 1..];
            let end = words
                .iter()
                .position(|v| matches!(v.as_str(), "--store" | "--await-lock"))
                .unwrap_or(words.len());
            let live = kind == Kind::Native && args[at] != "daemon";
            let path = PathBuf::from(words[..end].join(" "));
            let mut shared = false;
            if container.is_some() {
                let program = program(pid, &args, at);
                shared = program
                    .as_ref()
                    .is_ok_and(|p| self.entries.mounted(pid, p).is_some());
                if !shared {
                    match program.and_then(|p| container::foreign(pid, &p)) {
                        Ok(false) => (),
                        Err(why) if !ended() => return Err(why),
                        _ => continue,
                    }
                }
            }
            // Its clone need not exist here. Name it without probing a host socket.
            if shared || container.is_some() && container::unseen(pid) {
                let endpoint = self.endpoint(kind, &path);
                if shared || self.in_scope(&path, &endpoint) {
                    let item = Active::new(row, kind, path.clone(), path, endpoint);
                    list.push(Active { container, ..item });
                }
                continue;
            }
            let path = if path.is_absolute() {
                path
            } else if live {
                // The live child only accepts an absolute common directory.
                continue;
            } else {
                #[cfg(target_os = "linux")]
                {
                    let cwd = match fs::read_link(format!("/proc/{}/cwd", row.pid)) {
                        Err(_) if ended() => continue,
                        cwd => cwd.map_err(|e| format!("cannot inspect the Squeal process PID {pid}: {e}. It may run with another group than this shell. Run `squeal stop` in its worktree, then retry"))?,
                    };
                    let known = cwd.join(&path).canonicalize();
                    known.unwrap_or_else(|_| {
                        let cwd = cwd.to_string_lossy();
                        let path = Path::new(place::name(&cwd).0).join(path);
                        path.components().collect()
                    })
                }
                #[cfg(not(target_os = "linux"))]
                return Err(format!("cannot resolve daemon root for pid {}", row.pid).into());
            };
            if kind == Kind::Native {
                let prefix = (at > 1 || live).then_some(&args[..at]);
                let item = match self.native(row, &path, prefix) {
                    Err(_) if ended() => continue,
                    item => item?,
                };
                if let Some(item) = item {
                    list.push(Active { container, ..item });
                    continue;
                }
                if live || prefix.is_none() {
                    continue;
                }
                kind = Kind::Ts;
            }
            let endpoint = self.endpoint(kind, &path);
            if !self.in_scope(&path, &endpoint) {
                continue;
            }
            if kind == Kind::Ts {
                named.push(path.clone());
            }
            if !self.writer(row.pid, kind, &path, &endpoint) {
                continue;
            }
            let known = match kind {
                Kind::Ts => common_of(&path)?,
                _ => Some(path.clone()),
            };
            let place = match self.place(row.pid, kind, &path, known.as_deref()) {
                Err(_) if ended() => continue,
                place => place?,
            };
            let place::Place {
                common, deleted, ..
            } = place.ok_or_else(|| format!("cannot find clone for {}", path.display()))?;
            let item = Active::new(row, kind, path, common, endpoint);
            list.push(Active {
                container,
                deleted,
                ..item
            });
        }
        list.sort_by_key(|p| (p.kind, p.pid));
        Ok((list, named))
    }
}

fn common_of(root: &Path) -> Result<Option<PathBuf>> {
    layout::resolve_common_dir(root).map_err(|e| format!("{}: {e}", root.display()).into())
}

/// Name a path to stop only when a refused read proved it and nothing has
/// taken that path since: a reused path may now be another clone's.
fn recovery(main: &Path, former: Option<&Path>) -> String {
    match former {
        Some(path)
            if path
                .symlink_metadata()
                .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) =>
        {
            format!(
                "run `squeal stop {}` inside {}, then check again",
                super::install::quote(path),
                main.display()
            )
        }
        _ => "cannot verify its path, so nothing was stopped; check again".into(),
    }
}

impl Root {
    fn of(row: &squeal_json::Value) -> Option<Self> {
        let hex = |s: &str, n: usize| {
            s.len() == n
                && s.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        };
        let worktree = row["worktree"].as_str().filter(|s| hex(s, 16))?;
        let phase = row["phase"].as_str()?;
        let registration = match (phase, row.get("registration")?) {
            ("starting", squeal_json::Value::Null) => None,
            ("active" | "retiring" | "quarantined", token) => {
                Some(token.as_str().filter(|s| hex(s, 32))?.to_owned())
            }
            _ => return None,
        };
        Some(Self {
            path: PathBuf::new(),
            worktree: worktree.into(),
            phase: phase.into(),
            registration,
            removed: false,
        })
    }
}

impl Active {
    fn new(
        row: &ProcessRow,
        kind: Kind,
        root: PathBuf,
        common: PathBuf,
        endpoint: PathBuf,
    ) -> Self {
        Self {
            kind,
            pid: row.pid as i64,
            ticks: row.start_ticks,
            root,
            common,
            endpoint,
            incarnation: None,
            container: None,
            deleted: false,
            roots: vec![],
        }
    }

    pub(super) fn worktrees(&self) -> impl Iterator<Item = &Path> {
        std::iter::once(self.root.as_path()).chain(self.roots.iter().map(|r| r.path.as_path()))
    }

    pub fn line(&self) -> String {
        let place = self.container.as_deref().map(container::name);
        let place = place.map_or(String::new(), |p| format!(" {p}"));
        let kind = self.kind.name();
        let gone = if self.deleted { DELETED } else { "" };
        format!(
            "PID {}: {kind} {}{gone}{place}",
            self.pid,
            self.root.display()
        )
    }
    pub(super) fn because(&self, e: impl std::fmt::Display) -> Box<dyn std::error::Error> {
        format!("{}: {e}", self.line()).into()
    }
    pub fn print(&self, io: &mut Io<'_>) -> Result<()> {
        let own = if self.deleted { DELETED } else { "" };
        let roots = self.roots.iter().map(|r| {
            let removed = if r.removed { " (removed from Git)" } else { "" };
            (&r.path, removed)
        });
        for (path, gone) in std::iter::once((&self.root, own)).chain(roots) {
            writeln!(
                io.stdout,
                "  {} PID {}: {}{gone}",
                self.kind.name(),
                self.pid,
                path.display(),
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
        let owner = socket::ping_any(&s, end)?;
        let stats = socket::call(&s, &owner, &Request::Stats, end)?
            .map_err(|why| format!("native stats refused: {why:?}"))?;
        if stats["pid"] != self.pid {
            return Err("native daemon PID changed".into());
        }
        self.incarnation = Some(owner.incarnation);
        // Stats exposes worktree IDs, not paths. Resolve them through Git
        // first; only an ID Git no longer lists reads the store (recorded).
        let main = self.common.parent().ok_or("missing clone root")?.to_owned();
        let mut candidates = vec![main.clone()];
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
        candidates.sort();
        candidates.dedup();
        let rows = stats["roots"]
            .as_array()
            .ok_or("missing worktree inventory")?;
        let mut tokens = std::collections::BTreeSet::new();
        for row in rows {
            let root = Root::of(row).ok_or("invalid worktree inventory")?;
            if self.roots.iter().any(|r| r.worktree == root.worktree)
                || root
                    .registration
                    .as_ref()
                    .is_some_and(|t| !tokens.insert(t.clone()))
            {
                return Err("invalid worktree inventory".into());
            }
            let id = &root.worktree;
            let mut matches = candidates
                .iter()
                .filter(|p| layout::worktree_id_of_real_path(&p.to_string_lossy()) == *id);
            let path = match (matches.next(), matches.next()) {
                (Some(path), None) => path.clone(),
                (Some(_), Some(_)) => return Err(format!("ambiguous worktree {id}").into()),
                // Absent from Git: the store row may still name it. Never
                // skip a writer it cannot name (032-427).
                (None, _) => match recorded::former_root(&self.common, id) {
                    Ok(path) => {
                        self.roots.push(Root {
                            path,
                            removed: true,
                            ..root
                        });
                        continue;
                    }
                    Err(unnamed) => {
                        return Err(format!(
                            "native clone daemon PID {} for {} holds worktree {id}, which Git no longer lists ({}); {}",
                            self.pid,
                            main.display(),
                            unnamed.why,
                            recovery(&main, unnamed.former.as_deref()),
                        )
                        .into());
                    }
                },
            };
            self.roots.push(Root { path, ..root });
        }
        self.roots.sort();
        Ok(())
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::os::unix::{fs::symlink, net::UnixListener};

    // A fake process table with one row. No fd directory gives Darwin's None.
    pub fn host(home: &Path, comm: &str, args: &[&str], lock: Option<&Path>) -> Host {
        let pid = std::process::id();
        let dir = home.join(format!("proc/{pid}"));
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("stat"),
            format!("{pid} ({comm}) S {}1", "0 ".repeat(18)),
        )
        .unwrap();
        fs::write(dir.join("cmdline"), args.join("\0")).unwrap();
        if let Some(lock) = lock {
            fs::create_dir(dir.join("fd")).unwrap();
            symlink(lock, dir.join("fd/3")).unwrap();
        }
        Host {
            entries: container::Entries::default(),
            ps: Box::new(squeal_ps::ProcSource::new(home)),
            runtime: Some(home.join("run")),
            private_home: Some(home.into()),
        }
    }

    pub fn repo() -> tempfile::TempDir {
        let tmp = tempfile::tempdir_in(fs::canonicalize("/tmp").unwrap()).unwrap();
        fs::create_dir_all(tmp.path().join("work tree/.git")).unwrap();
        fs::create_dir(tmp.path().join("run")).unwrap();
        tmp
    }

    fn native(launcher: &str, role: &str, target: &str) {
        let tmp = repo();
        let home = tmp.path();
        let bin = home.join("My App").join(launcher);
        fs::create_dir(bin.parent().unwrap()).unwrap();
        symlink(std::env::current_exe().unwrap(), &bin).unwrap();
        let root = home.join("work tree");
        let common = root.join(".git");
        let target = home.join(target);
        let args = vec![bin.to_str().unwrap(), role, target.to_str().unwrap()];
        let line = args.join(" ");
        for (comm, argv) in [("My", line.split(' ').collect()), (launcher, args)] {
            let host = host(home, comm, &argv, None);
            let items = host.discover().unwrap();
            assert_eq!(items.len(), 1, "{argv:?}");
            assert_eq!(items[0].kind, Kind::Native);
            assert_eq!(items[0].root, common);
            assert_eq!(items[0].common, common);
            assert_eq!(items[0].endpoint, host.endpoint(Kind::Native, &common));
        }
    }

    #[test]
    fn split_daemon() {
        native("squeal", "daemon", "work tree");
    }

    #[test]
    fn split_serve_live() {
        native("squeal", "--serve-live", "work tree");
    }

    #[test]
    fn split_serve_live_inherited() {
        native("squeal", "--serve-live-inherited", "work tree");
    }

    #[test]
    fn renamed_native_live_launchers() {
        for role in ["--serve-live", "--serve-live-inherited"] {
            native("squeal-beta", role, "work tree/.git");
        }
    }

    #[test]
    fn split_daemon_with_a_removed_binary_needs_its_own_lock_or_pid() {
        use squeal_json::{array, object};
        use std::sync::{
            Arc,
            atomic::{AtomicUsize, Ordering::SeqCst},
        };
        struct Stats(String, AtomicUsize);
        impl socket::Handler for Stats {
            fn handle(&self, request: Request, _: Instant) -> socket::Reply {
                assert!(matches!(request, Request::Stats));
                let pid = i64::from(std::process::id()) + self.1.fetch_add(1, SeqCst) as i64;
                let row = object! {"worktree"=>self.0.as_str(), "phase"=>"active", "registration"=>"a".repeat(32)};
                Ok(object! {"pid"=>pid, "roots"=>array![row]})
            }
        }

        let tmp = repo();
        let home = tmp.path();
        let root = home.join("work tree");
        let common = root.join(".git");
        let line = format!("{}/My App/squeal daemon {}", home.display(), root.display());
        let args = line.split(' ').collect::<Vec<_>>();
        let mut candidate = host(home, "My", &args, None);
        assert!(candidate.discover().unwrap().is_empty());
        for dir in ["objects", "refs", "squeal"] {
            fs::create_dir(common.join(dir)).unwrap();
        }
        fs::write(common.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        for name in [
            "store.sqlite",
            "code.sqlite",
            "lint.sqlite",
            "daemon-launch.lock",
            "daemon-lifetime.lock",
        ] {
            fs::write(common.join("squeal").join(name), []).unwrap();
        }
        let scratch = Scratch::open_live_in(&root, candidate.runtime.clone()).unwrap();
        let guard = squeal_daemon::launch::ServerGuard::acquire(&scratch).unwrap();
        let calls = Arc::new(Stats(
            layout::worktree_id_for(&root).unwrap(),
            AtomicUsize::new(0),
        ));
        let server = socket::Server::bind(&scratch, guard.lifetime_file(), calls.clone()).unwrap();
        server.ready();
        candidate.private_home = Some(home.join("separate"));
        let items = candidate.discover().unwrap();
        assert_eq!(calls.1.load(SeqCst), 1);
        assert_eq!(items[0].kind, Kind::Native);
        assert_eq!(items[0].incarnation.as_deref(), Some(server.incarnation()));
        assert_eq!(items[0].roots.len(), 1);
        assert_eq!(
            (&items[0].roots[0].path, items[0].roots[0].removed),
            (&root, false)
        );
        candidate.private_home = None;
        assert!(candidate.discover().unwrap().is_empty());
        assert_eq!(calls.1.load(SeqCst), 2);
        server.close().unwrap();
        let locked = host(home, "My", &args, Some(&scratch.lifetime_lock().unwrap()));
        assert_eq!(locked.discover().unwrap()[0].kind, Kind::Native);
    }

    #[test]
    fn recovery_names_only_a_proven_path_that_is_still_absent() {
        let tmp = repo();
        let main = tmp.path().join("work tree");
        let gone = tmp.path().join("it's gone");
        let advice = recovery(&main, Some(&gone));
        let parent = tmp.path().display();
        let expected = format!("`squeal stop '{parent}/it'\\''s gone'`");
        assert!(advice.contains(&expected), "{advice}");
        // A reused path, or none at all, is never named.
        fs::create_dir(&gone).unwrap();
        for former in [Some(gone.as_path()), None] {
            let advice = recovery(&main, former);
            assert!(!advice.contains("squeal stop"), "{advice}");
            assert!(advice.contains("nothing was stopped"), "{advice}");
        }
    }

    // The installer's registration checks, row by row (032-427).
    #[test]
    fn stats_rows_pin_worktree_phase_and_token() {
        use squeal_json::{Value, object};
        let id = "0123456789abcdef";
        let token = "b".repeat(32);
        let row = |w: Value, phase: &str, r: Value| object! {"worktree"=>w, "phase"=>phase, "registration"=>r};
        for valid in [
            row(id.into(), "active", token.as_str().into()),
            row(id.into(), "retiring", token.as_str().into()),
            row(id.into(), "quarantined", token.as_str().into()),
            row(id.into(), "starting", Value::Null),
        ] {
            assert!(Root::of(&valid).is_some(), "{valid:?}");
        }
        for invalid in [
            row(id.into(), "unknown", token.as_str().into()),
            row(
                Value::Array(vec![id.into()]),
                "active",
                token.as_str().into(),
            ),
            row("0123456789ABCDEF".into(), "active", token.as_str().into()),
            row("0123456789abcde".into(), "active", token.as_str().into()),
            row(id.into(), "active", Value::Null),
            row(id.into(), "active", "A".repeat(32).into()),
            row(id.into(), "active", "g".repeat(32).into()),
            row(id.into(), "active", "a".repeat(31).into()),
            row(id.into(), "active", "a".repeat(33).into()),
            row(id.into(), "starting", token.as_str().into()),
            object! {"worktree"=>id, "phase"=>"starting"},
        ] {
            assert!(Root::of(&invalid).is_none(), "{invalid:?}");
        }
    }

    #[test]
    fn ordinary_node_without_a_writer_is_ignored_before_clone_resolution() {
        let tmp = repo();
        let home = tmp.path();
        for path in [home.join("work tree"), home.to_owned()] {
            for role in ["daemon", "store-process"] {
                let args = [
                    "node",
                    "/myapp/dist/cli/index.js",
                    role,
                    path.to_str().unwrap(),
                ];
                assert!(
                    host(home, "node", &args, None)
                        .discover()
                        .unwrap()
                        .is_empty(),
                    "{args:?}"
                );
            }
        }
    }

    #[test]
    fn node_script_roles_are_not_native_even_for_the_global_bin() {
        let tmp = repo();
        let home = tmp.path();
        let root = home.join("work tree");
        let id = layout::worktree_id_for(&root).unwrap();
        let lock = root.join(format!(".git/squeal/locks/{id}.sqlite"));
        let fixture = host(home, "node", &[], None);
        let _socket = UnixListener::bind(fixture.endpoint(Kind::Ts, &root)).unwrap();
        for (comm, prefix, fd) in [
            ("node", vec!["node", "/tmp/My App/bin/squeal"], None),
            ("node", vec!["node", "/tmp/My", "App/bin/squeal"], None),
            ("node", vec!["node", "--no-warnings", "squeal"], None),
            (
                "node22",
                vec!["/bin/node22", "/usr/bin/squeal"],
                Some(lock.as_path()),
            ),
        ] {
            let mut args = prefix;
            args.extend(["daemon", root.to_str().unwrap(), "--await-lock", "10"]);
            let items = host(home, comm, &args, fd).discover().unwrap();
            assert_eq!(items.len(), 1, "{args:?}");
            assert_eq!(items[0].kind, Kind::Ts);
            assert_eq!(items[0].root, root);
            assert_eq!(items[0].common, root.join(".git"));
        }
    }

    #[test]
    fn script_and_native_roles_require_a_matching_launcher() {
        let tmp = repo();
        let home = tmp.path();
        let root = home.join("work tree");
        let path = root.to_str().unwrap();
        let fixture = host(home, "node", &[], None);
        let _sockets = [Kind::Ts, Kind::Store]
            .map(|kind| UnixListener::bind(fixture.endpoint(kind, &root)).unwrap());
        for script in [
            "squeal.mjs",
            "/plugin/dist/cli/squeal.mjs",
            "/checkout/dist/cli/index.js",
            "dist/cli/index.js",
            "squeal",
        ] {
            for (role, kind, flag) in [
                ("daemon", Kind::Ts, "--await-lock"),
                ("store-process", Kind::Store, "--store"),
            ] {
                let args = ["node", script, role, path, flag, "code"];
                let items = host(home, args[0], &args, None).discover().unwrap();
                assert_eq!(items.len(), 1, "{args:?}");
                assert_eq!(items[0].kind, kind);
                assert_eq!(items[0].root, root);
            }
        }
        let args = ["/bin/squeal", "daemon", path];
        let items = host(home, "squeal", &args, None).discover().unwrap();
        assert_eq!(items[0].kind, Kind::Native);
        for args in [
            ["node", "other-squeal", "daemon", path],
            ["node", "/other/cli/index.js", "daemon", path],
            ["node", "/notdist/cli/index.js", "store-process", path],
            ["node", "squeal.mjs", "status", path],
            ["node", "squeal.mjs", "--serve-live", path],
            ["other", "--serve-live", path, "--store"],
            ["other", "--serve-live", "relative", "--store"],
            ["node", "squeal", "--serve-live", path],
            ["node", "squeal", "--serve-live-inherited", path],
        ] {
            assert!(
                host(home, args[0], &args, None)
                    .discover()
                    .unwrap()
                    .is_empty(),
                "{args:?}"
            );
        }
    }

    fn ignored_script(role: &str) {
        let tmp = repo();
        let home = tmp.path();
        let bin = home.join("My App/squeal");
        fs::create_dir(bin.parent().unwrap()).unwrap();
        fs::write(&bin, "#!/usr/bin/env node\n").unwrap();
        fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
        for root in [home.join("work tree"), home.join("plain")] {
            fs::create_dir_all(&root).unwrap();
            let script = [bin.to_str().unwrap(), role, root.to_str().unwrap()];
            let line = script.join(" ");
            let ignored = |comm, args: &[&str]| {
                let items = host(home, comm, args, None).discover().unwrap();
                assert!(items.is_empty(), "{args:?}: {items:?}");
            };
            for node in ["node", "node22"] {
                let mut args = vec![node];
                args.extend(script);
                ignored(node, &args);
                ignored(node, &args.join(" ").split(' ').collect::<Vec<_>>());
            }
            ignored("My", &line.split(' ').collect::<Vec<_>>());
            if role != "daemon" {
                ignored("squeal", &script);
            }
        }
    }

    #[test]
    fn ignored_script_daemon() {
        ignored_script("daemon");
    }

    #[test]
    fn ignored_script_serve_live() {
        ignored_script("--serve-live");
    }

    #[test]
    fn ignored_script_serve_live_inherited() {
        ignored_script("--serve-live-inherited");
    }
}
