//! One full history per repository, whose worktrees add what came after it.
//! Validate the advertised refs before publication. A caller's hard link
//! outlives cache pruning.
use super::{GitState, check, git, git_state_of, pause};
use crate::provider::MachineResult;
use rusqlite::{Connection, ErrorCode};
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::{Duration, Instant, SystemTime},
};
pub const SINGLE_THREAD_PACK: [&str; 2] = ["-c", "pack.threads=1"];
pub fn full_bundle_key(local: &GitState) -> String {
    let text = local
        .refs
        .lines()
        .filter(|l| !l.starts_with("ref "))
        .collect::<Vec<_>>()
        .join("\n");
    squeal_keys::digest::sha256_text(&text)[..24].into()
}
/// The name also records that the history was whole when it was packed. What
/// a cut one (shallow, grafts) lacks cannot be told from its refs, so it only
/// serves its own HEAD and tag map, under a plain name.
const WHOLE: &str = "whole.bundle";

pub fn create_git_bundle(
    env: &WorktreeEnv,
    target: &Path,
    args: &[&str],
    ms: u64,
    cancel: Option<&AtomicBool>,
) -> MachineResult<()> {
    pack(env, target, args, "", ms, cancel)
}
pub(super) fn pack(
    env: &WorktreeEnv,
    target: &Path,
    args: &[&str],
    input: &str,
    ms: u64,
    cancel: Option<&AtomicBool>,
) -> MachineResult<()> {
    let mut cmd = git::command(env)?;
    cmd.args(SINGLE_THREAD_PACK)
        .args(["bundle", "create", "-q"])
        .arg(target)
        .args(args);
    git::run(&mut cmd, input.as_bytes(), ms, cancel)?;
    Ok(())
}
fn lock(path: &Path, ms: u64, cancel: Option<&AtomicBool>) -> MachineResult<Connection> {
    let start = Instant::now();
    let timeout = Duration::from_millis(ms);
    loop {
        check(cancel)?;
        let db = Connection::open(path)?;
        db.busy_timeout(Duration::ZERO)?;
        db.query_row("PRAGMA locking_mode = EXCLUSIVE", [], |_| Ok(()))?;
        match db.execute_batch("BEGIN EXCLUSIVE") {
            Ok(()) => return Ok(db),
            Err(e)
                if matches!(
                    e.sqlite_error_code(),
                    Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)
                ) => {}
            Err(e) => return Err(e.into()),
        }
        // Exclusive mode retains intermediate locks until the connection closes.
        drop(db);
        let left = timeout.saturating_sub(start.elapsed());
        if left.is_zero() {
            return Err("bundle cache lock timed out".into());
        }
        pause((left.as_millis() as u64).min(50), cancel)?;
    }
}
/// The refs a bundle advertises.
fn heads(env: &WorktreeEnv, path: &Path, cancel: Option<&AtomicBool>) -> Option<GitState> {
    let mut cmd = git::command(env).ok()?;
    cmd.args(["bundle", "list-heads"]).arg(path);
    let text = git::run(&mut cmd, &[], 30_000, cancel).ok()?;
    git_state_of(&format!(".\n{text}\n.\n"))
}
fn matches(env: &WorktreeEnv, path: &Path, local: &GitState, cancel: Option<&AtomicBool>) -> bool {
    heads(env, path, cancel).is_some_and(|got| {
        got.head == local.head && full_bundle_key(&got) == full_bundle_key(local)
    })
}
/// Oldest first.
fn bundles(dir: &Path) -> Vec<(SystemTime, PathBuf)> {
    let mut files = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|f| {
            let p = f.path();
            (p.extension()? == "bundle").then_some((f.metadata().ok()?.modified().ok()?, p))
        })
        .collect::<Vec<_>>();
    files.sort_unstable();
    files
}
fn prune(dir: &Path, keep: &Path) {
    let mut others = bundles(dir);
    others.retain(|(_, p)| p != keep);
    others.pop();
    for (_, path) in others {
        let _ = fs::remove_file(path);
    }
}
/// The common directory, and whether all of the history is here.
pub(super) fn repository(
    env: &WorktreeEnv,
    cancel: Option<&AtomicBool>,
) -> MachineResult<(PathBuf, bool)> {
    let args = ["rev-parse", "--git-common-dir", "--is-shallow-repository"];
    let text = git::text(env, &args, cancel)?;
    let (common, shallow) = text
        .trim_end()
        .rsplit_once('\n')
        .filter(|(common, _)| !common.trim().is_empty())
        .ok_or("no common directory")?;
    let common = env.root().join(common);
    let whole = shallow == "false" && !common.join("info/grafts").exists();
    Ok((common, whole))
}
pub(super) struct Cache<'a> {
    pub(super) env: &'a WorktreeEnv,
    pub(super) local: &'a GitState,
    dir: PathBuf,
    whole: bool,
    pub(super) ms: u64,
    pub(super) cancel: Option<&'a AtomicBool>,
}
impl<'a> Cache<'a> {
    pub(super) fn open(
        env: &'a WorktreeEnv,
        local: &'a GitState,
        ms: u64,
        cancel: Option<&'a AtomicBool>,
    ) -> MachineResult<Self> {
        let (common, whole) = repository(env, cancel)?;
        let dir = common.join("squeal/remote-bundles");
        fs::create_dir_all(&dir)?;
        Ok(Self {
            env,
            local,
            dir,
            whole,
            ms,
            cancel,
        })
    }
    fn path(&self) -> PathBuf {
        let end = if self.whole { WHOLE } else { "bundle" };
        self.dir
            .join(format!("{}.{end}", full_bundle_key(self.local)))
    }
    fn exact(&self, target: &Path) -> Option<GitState> {
        let path = self.path();
        (path.is_file() && matches(self.env, &path, self.local, self.cancel)).then_some(())?;
        pin(&path, target).ok()?;
        Some(self.local.clone())
    }
    /// The newest whole history whose HEAD this repository still has.
    fn base(&self, target: &Path, refused: &[String]) -> Option<GitState> {
        if !self.whole {
            return None;
        }
        let mut files = bundles(&self.dir);
        files.retain(|(_, p)| p.to_string_lossy().ends_with(&format!(".{WHOLE}")));
        files.iter().rev().find_map(|(_, path)| {
            let held = heads(self.env, path, self.cancel)?;
            let named = format!("{}.{WHOLE}", full_bundle_key(&held));
            (path.file_name()?.to_str()? == named && !refused.contains(&held.refs)).then_some(())?;
            let commit = format!("{}^{{commit}}", held.head);
            git::text(self.env, &["cat-file", "-e", &commit], self.cancel).ok()?;
            pin(path, target).ok()?;
            Some(held)
        })
    }
    /// What `target` holds afterwards: the local HEAD and tags or, unless
    /// `refused` is None, a base that is not in it. Only packing takes the lock:
    /// a copy that waited for another one's looks again before it packs its own.
    pub(super) fn fill(
        &self,
        target: &Path,
        refused: Option<&[String]>,
    ) -> MachineResult<GitState> {
        let find = || self.exact(target).or_else(|| self.base(target, refused?));
        if let Some(held) = find() {
            return Ok(held);
        }
        let _guard = lock(&self.dir.join("bundle.lock.sqlite"), self.ms, self.cancel)?;
        if let Some(held) = find() {
            return Ok(held);
        }
        check(self.cancel)?;
        let path = self.path();
        self.pack(&path)?;
        prune(&self.dir, &path);
        pin(&path, target)?;
        Ok(self.local.clone())
    }
    fn pack(&self, path: &Path) -> MachineResult<()> {
        let (env, local, cancel) = (self.env, self.local, self.cancel);
        let shown = git::text(env, &["show-ref", "--head", "--tags"], cancel)?;
        if git_state_of(&format!(".\n{shown}\n.\n"))
            .is_none_or(|s| full_bundle_key(&s) != full_bundle_key(local))
        {
            return Err("git refs changed".into());
        }
        let tmp = tempfile::tempdir_in(&self.dir)?;
        let new = tmp.path().join("new.bundle");
        create_git_bundle(env, &new, &["HEAD", "--tags"], self.ms, cancel)?;
        if !matches(env, &new, local, cancel) || repository(env, cancel)?.1 != self.whole {
            return Err("git refs changed while packing".into());
        }
        fs::rename(new, path)?;
        Ok(())
    }
}
fn pin(cached: &Path, target: &Path) -> MachineResult<()> {
    if fs::hard_link(cached, target).is_err() {
        // Copy to a private name, never truncate a previous hard link.
        let tmp = tempfile::NamedTempFile::new_in(target.parent().unwrap())?;
        fs::copy(cached, tmp.path())?;
        tmp.persist(target)?;
    }
    Ok(())
}
pub fn shared_full_bundle(
    env: &WorktreeEnv,
    local: &GitState,
    dir: &Path,
    ms: u64,
    cancel: Option<&AtomicBool>,
) -> MachineResult<PathBuf> {
    check(cancel)?;
    let path = dir.join("full.bundle");
    // A base that did not serve can be there.
    let _ = fs::remove_file(&path);
    // The cache is optional, including on read-only repositories and when busy.
    if Cache::open(env, local, ms, cancel)
        .and_then(|cache| cache.fill(&path, None))
        .is_err()
    {
        check(cancel)?;
        create_git_bundle(env, &path, &["HEAD", "--tags"], ms, cancel)?;
    }
    check(cancel)?;
    Ok(path)
}
