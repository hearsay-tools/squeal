//! A live Rust server owns one clone, even with no registered worktrees.
use super::{FoundDaemon, VACANT_LOCK_WAIT_MS, store_path_of};
use crate::model::path::join;
use crate::{Access, LockEntry, ProcessRow, PsPlatform, PsSource};
use squeal_store::layout;
use std::fs;
use std::io::Read;
use std::path::Path;

impl FoundDaemon {
    pub fn is_native(&self) -> bool {
        self.harness.as_deref() == Some("native")
    }
}

fn command(args: &[String], platform: PsPlatform) -> Option<(&str, String)> {
    let [exe, verb, dir, rest @ ..] = args else {
        return None;
    };
    if !Path::new(exe).ends_with("squeal")
        || !matches!(verb.as_str(), "--serve-live" | "--serve-live-inherited")
        || !Path::new(dir).is_absolute()
        || (!rest.is_empty() && platform != PsPlatform::Darwin)
    {
        return None;
    }
    // Darwin's ps joins argv with spaces. The only operand is the whole common directory.
    let common = args[2..].join(" ");
    let common = fs::canonicalize(&common)
        .ok()
        .and_then(|path| path.to_str().map(str::to_owned))
        .unwrap_or_else(|| join(&[&common, "."]));
    Some((exe, common))
}

pub(super) fn found(
    source: &dyn PsSource,
    row: &ProcessRow,
    args: &[String],
    locks: Option<&[LockEntry]>,
) -> Option<FoundDaemon> {
    let (exe, common) = command(args, source.platform())?;
    let root = Path::new(&common)
        .parent()
        .filter(|_| Path::new(&common).ends_with(".git"))?;
    let lock = join(&[&common, "squeal", "daemon-lifetime.lock"]);
    Some(FoundDaemon {
        row: row.clone(),
        script: exe.to_owned(),
        root: Some(root.to_str()?.to_owned()),
        lock_wait_ms: VACANT_LOCK_WAIT_MS,
        version: version(Path::new(exe)),
        harness: Some("native".into()),
        plugins: None,
        marketplace: None,
        // The existing per-daemon identity is the socket key, not a registration id.
        worktree_id: Some(layout::clone_id_of(&common)),
        holds_lock: holds_lifetime(source, row.pid, Path::new(&lock), locks),
        lock_path: Some(lock),
        store_path: Some(store_path_of(&common)),
        common_dir: Some(common),
    })
}

pub(super) fn holds_lifetime(
    source: &dyn PsSource,
    pid: f64,
    path: &Path,
    locks: Option<&[LockEntry]>,
) -> Option<bool> {
    // Inherited flocks can still name the launcher, even after it has exited. A
    // different PID in /proc/locks does not disprove ownership by this descriptor.
    if let Some(locks) = locks
        && let Some(key) = source.file_key(path)
    {
        let owner = locks.iter().find(|l| {
            l.kind == "FLOCK" && !l.blocked && l.access == Access::Write && l.file == key
        });
        if owner.is_some_and(|l| l.pid == Some(pid)) {
            return Some(true);
        }
        return source
            .lifetime_lock_held(pid, path)
            .or_else(|| owner.is_none().then_some(false));
    }
    source.lifetime_lock_held(pid, path)
}

fn version(exe: &Path) -> Option<String> {
    let bin = exe.parent()?;
    if bin.ends_with("bin") {
        let bundle = bin.parent()?;
        if bundle.parent().is_some_and(|p| p.ends_with("versions")) {
            return Some(bundle.file_name()?.to_str()?.to_owned());
        }
        if let Some(v) = manifest(bundle) {
            return Some(v);
        }
    }
    manifest(bin)
}

fn manifest(dir: &Path) -> Option<String> {
    if !dir.is_absolute() {
        return None;
    }
    let path = dir.join("bundle.json");
    if !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let mut json = String::new();
    fs::File::open(path)
        .ok()?
        .take(1024 * 1024)
        .read_to_string(&mut json)
        .ok()?;
    let value = squeal_json::parse(&json).ok()?;
    let version = value.get("version")?.as_str()?;
    (!version.is_empty()).then(|| version.to_owned())
}

#[test]
fn darwin_ps_splits_the_one_operand_at_spaces() {
    let args = [
        "/bin/squeal",
        "--serve-live-inherited",
        "/repo",
        "with",
        "spaces/.git",
    ]
    .map(str::to_owned);
    assert_eq!(
        command(&args, PsPlatform::Darwin),
        Some(("/bin/squeal", "/repo with spaces/.git".into()))
    );
    assert_eq!(command(&args, PsPlatform::Linux), None);
}
