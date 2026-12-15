//! One full history per repository, HEAD and tag map. Validate the advertised
//! refs before publication. A caller's hard link outlives cache pruning.
use super::{GitState, check, git, git_state_of, pause};
use crate::provider::MachineResult;
use rusqlite::{Connection, ErrorCode};
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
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
pub fn create_git_bundle(
    env: &WorktreeEnv,
    target: &Path,
    args: &[&str],
    ms: u64,
    cancel: Option<&AtomicBool>,
) -> MachineResult<()> {
    let mut cmd = git::command(env)?;
    cmd.args(SINGLE_THREAD_PACK)
        .args(["bundle", "create", "-q"])
        .arg(target)
        .args(args);
    git::run(&mut cmd, &[], ms, cancel)?;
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
fn matches(env: &WorktreeEnv, path: &Path, local: &GitState, cancel: Option<&AtomicBool>) -> bool {
    let Ok(mut cmd) = git::command(env) else {
        return false;
    };
    let Ok(text) = git::run(
        cmd.args(["bundle", "list-heads"]).arg(path),
        &[],
        30_000,
        cancel,
    ) else {
        return false;
    };
    git_state_of(&format!(".\n{text}\n.\n")).is_some_and(|got| {
        got.head == local.head && full_bundle_key(&got) == full_bundle_key(local)
    })
}
fn prune(dir: &Path, keep: &Path) {
    let Ok(files) = fs::read_dir(dir) else { return };
    let mut others = files
        .filter_map(Result::ok)
        .filter_map(|f| {
            let p = f.path();
            (p != keep && p.extension()? == "bundle")
                .then_some((f.metadata().ok()?.modified().ok()?, p))
        })
        .collect::<Vec<_>>();
    others.sort_unstable();
    others.pop();
    for (_, path) in others {
        let _ = fs::remove_file(path);
    }
}
fn cache(
    env: &WorktreeEnv,
    local: &GitState,
    target: &Path,
    ms: u64,
    cancel: Option<&AtomicBool>,
) -> MachineResult<()> {
    let common = git::text(env, &["rev-parse", "--git-common-dir"], cancel)?;
    if common.trim().is_empty() {
        return Err("no common directory".into());
    }
    let dir = env
        .root()
        .join(common.trim_end())
        .join("squeal/remote-bundles");
    fs::create_dir_all(&dir)?;
    let _guard = lock(&dir.join("bundle.lock.sqlite"), ms, cancel)?;
    let key = full_bundle_key(local);
    let cached = dir.join(format!("{key}.bundle"));
    if !cached.is_file() || !matches(env, &cached, local, cancel) {
        let shown = git::text(env, &["show-ref", "--head", "--tags"], cancel)?;
        if git_state_of(&format!(".\n{shown}\n.\n")).is_none_or(|s| full_bundle_key(&s) != key) {
            return Err("git refs changed".into());
        }
        let tmp = tempfile::tempdir_in(&dir)?;
        let path = tmp.path().join("new.bundle");
        create_git_bundle(env, &path, &["HEAD", "--tags"], ms, cancel)?;
        if !matches(env, &path, local, cancel) {
            return Err("git refs changed while packing".into());
        }
        fs::rename(path, &cached)?;
        prune(&dir, &cached);
    }
    check(cancel)?;
    if fs::hard_link(&cached, target).is_err() {
        // Copy to a private name, never truncate a previous hard link.
        let tmp = tempfile::NamedTempFile::new_in(target.parent().unwrap())?;
        fs::copy(&cached, tmp.path())?;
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
    // The cache is optional, including on read-only repositories and when busy.
    if cache(env, local, &path, ms, cancel).is_err() {
        check(cancel)?;
        create_git_bundle(env, &path, &["HEAD", "--tags"], ms, cancel)?;
    }
    check(cancel)?;
    Ok(path)
}
