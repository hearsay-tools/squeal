//! Public lifecycle commands. A worktree registration and a clone lifetime
//! are distinct: never stop a sibling just because it owns the socket.
mod guard;
mod legacy;
mod marks;
pub(crate) use marks::until_start;
mod native;
pub(crate) use native::left;
mod remove;
mod start;
mod stop;
pub(crate) use stop::{DeadRetire, checkout_reads, retire_dead};
pub(crate) mod store;
mod takeover;
pub(crate) use takeover::take_over;

use crate::Io;
use squeal_store::layout;
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const SOCKET: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(50);

struct Repo {
    root: PathBuf,
    dir: PathBuf,
    id: String,
}
impl Repo {
    fn resolve(root: PathBuf) -> Result<Self> {
        let dot = root.join(".git");
        let common =
            layout::resolve_common_dir(&root)?.ok_or("cannot resolve git common directory")?;
        if common != dot {
            // A linked worktree must name its own admin directory and be named back.
            let admin = layout::git_dir_of(&root)?.ok_or("missing git directory")?;
            if !dot.symlink_metadata()?.is_file()
                || !common.ends_with(".git")
                || !admin.join("gitdir").symlink_metadata()?.is_file()
                || !admin.join("commondir").symlink_metadata()?.is_file()
                || admin.parent() != Some(&common.join("worktrees"))
                || admin.canonicalize()? != admin
                || Path::new(fs::read_to_string(admin.join("gitdir"))?.trim()) != dot
            {
                return Err("invalid linked worktree".into());
            }
        }
        let id = layout::worktree_id_for(&root)?;
        let dir = common.join("squeal");
        for p in [&dir, &dir.join("locks")] {
            if let Some(m) = stat(p)?
                && !m.is_dir()
            {
                return Err(format!("unsafe directory {}", p.display()).into());
            }
        }
        Ok(Self { root, dir, id })
    }
    fn lock(&self) -> PathBuf {
        self.dir.join(format!("locks/{}.sqlite", self.id))
    }
    fn common(&self) -> &Path {
        self.dir.parent().unwrap()
    }
    fn key(&self, prefix: &str) -> String {
        format!("{prefix}:{}", self.id)
    }
}
fn stat(path: &Path) -> io::Result<Option<fs::Metadata>> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        result => result.map(Some),
    }
}
fn absent(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
    )
}
fn command(io: &Io<'_>) -> String {
    squeal_status::harness::status_command(io.env, &std::env::current_exe().unwrap_or_default())
        .to_string_lossy()
        .into_owned()
}
fn now(io: &Io<'_>) -> i64 {
    crate::clock(io.env) as i64
}

pub(super) fn run(name: &str, args: &[String], io: &mut Io<'_>) -> u8 {
    match dispatch(name, args, io) {
        Ok(code) => code,
        Err(e) => {
            let _ = writeln!(io.stderr, "squeal: {e}");
            1
        }
    }
}
fn dispatch(name: &str, args: &[String], io: &mut Io<'_>) -> Result<u8> {
    let at = name == "stop" && args.first().is_some_and(|s| s == "--at");
    let (flag, usage) = match name {
        "stop" if at => (None, "stop --at <commit>"),
        "stop" => (Some("--until-start"), "stop [--until-start] [root]"),
        "remove" => (Some("--config"), "remove [--config]"),
        _ => (None, "start [root]"),
    };
    let rest = &args[usize::from(at)..];
    let paths: Vec<_> = rest.iter().filter(|s| Some(s.as_str()) != flag).collect();
    if paths.len() < usize::from(at)
        || paths.len() > 1 + usize::from(at)
        || paths.iter().any(|s| s.starts_with('-'))
    {
        writeln!(io.stderr, "usage: squeal {usage}")?;
        return Ok(2);
    }
    let enabled = paths.len() != rest.len();
    let named = paths.get(usize::from(at));
    let path = named.map_or_else(|| io.cwd.clone(), |s| layout::normalize(&io.cwd.join(s)));
    if name == "stop" && !at && named.is_some() && stat(&path)?.is_none() {
        if enabled {
            return Err(format!("{} does not exist, so there is no worktree to hold; create it first, or drop --until-start to stop the daemon of a removed one; nothing stopped",path.display()).into());
        }
        return stop::removed(&path, io);
    }
    let root = layout::find_worktree_root(&path).ok_or_else(|| {
        format!(
            "{} is not inside a git worktree",
            named.map_or_else(|| path.display().to_string(), |s| s.to_string())
        )
    })?;
    if name != "start" && named.is_some() && root != path.canonicalize()? {
        return Err(format!(
            "{} is not a worktree root (it lies inside {}); nothing {}",
            path.display(),
            root.display(),
            if name == "stop" { "stopped" } else { "removed" }
        )
        .into());
    }
    if name == "remove" && named.is_some() && path != root {
        return Err("refusing a symlinked root".into());
    }
    let repo = Repo::resolve(root)?;
    match name {
        "start" => start::run(&repo, io),
        "stop" if at => stop::at(&repo, paths[0], io),
        "stop" => stop::run(&repo, enabled, io),
        _ => remove::run(&repo, enabled, io),
    }
}

// Never let an inherited GIT_DIR redirect a checkout operation to another clone.
fn git(repo: &Repo) -> std::process::Command {
    let mut cmd = std::process::Command::new("git");
    cmd.current_dir(&repo.root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .args(["-c", "core.hooksPath=/dev/null"]);
    cmd
}
