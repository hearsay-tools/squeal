//! A live Rust server owns one clone, even with no registered worktrees.
use super::{FoundDaemon, VACANT_LOCK_WAIT_MS, store_path_of};
use crate::model::path::join;
use crate::{Access, LockEntry, ProcessRow, PsPlatform, PsSource};
use squeal_store::layout;
use std::fs;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

impl FoundDaemon {
    pub fn is_native(&self) -> bool {
        self.harness.as_deref() == Some("native")
    }
}

struct Command {
    exe: String,
    dir: String,
    // Only `daemon <root>` takes a wait. The two child entries take a common dir.
    foreground_wait: Option<u64>,
}

fn command(args: &[String], platform: PsPlatform) -> Option<Command> {
    // /proc preserves NUL boundaries. Only Darwin's `ps` flattens both paths.
    let at = match platform {
        PsPlatform::Linux => 1,
        PsPlatform::Darwin => args.iter().position(|a| {
            matches!(
                a.as_str(),
                "--serve-live" | "--serve-live-inherited" | "daemon"
            )
        })?,
    };
    let verb = args.get(at)?;
    let prefix = &args[..at];
    let operands = &args[at + 1..];
    let (path, foreground_wait) = match verb.as_str() {
        "--serve-live" | "--serve-live-inherited" => (operands, None),
        "daemon" => match operands {
            [path @ .., flag, ms] if flag == "--await-lock" => {
                if !ms.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                let wait = ms.parse::<u64>().ok()?;
                if wait > 3_600_000 {
                    return None;
                }
                (path, Some(wait))
            }
            _ => (operands, Some(0)),
        },
        _ => return None,
    };
    let [first, rest @ ..] = prefix else {
        return None;
    };
    let [dir, more @ ..] = path else { return None };
    if dir.is_empty() || dir.starts_with('-') || first.is_empty() {
        return None;
    }
    let (exe, dir) = match platform {
        PsPlatform::Linux if more.is_empty() => (first.clone(), dir.clone()),
        PsPlatform::Linux => return None,
        PsPlatform::Darwin => {
            // A wrapper and an absolute script, or a shell and its options, are
            // not fragments of the same executable. Preserve repeated spaces.
            if (!Path::new(first).is_absolute() && !(first == "squeal" && rest.is_empty()))
                || rest.iter().any(|s| s.starts_with(['/', '-']))
                || more
                    .iter()
                    .any(|s| s.starts_with('/') || s == "--await-lock")
            {
                return None;
            }
            (prefix.join(" "), path.join(" "))
        }
    };
    Some(Command {
        exe,
        dir,
        foreground_wait,
    })
}

fn common_dir(source: &dyn PsSource, pid: f64, cmd: &Command) -> Option<String> {
    let dir = Path::new(&cmd.dir);
    if cmd.foreground_wait.is_some() {
        // Never resolve a relative root against the observer's cwd. An open
        // lifetime descriptor also survives a worktree being removed.
        if dir.is_absolute()
            && let Ok(Some(common)) = layout::resolve_common_dir(dir)
        {
            return Some(common.to_str()?.to_owned());
        }
        let lock = source.lifetime_lock_path(pid)?;
        return Some(lock.parent()?.parent()?.to_str()?.to_owned());
    }
    if !dir.is_absolute() || !dir.ends_with(".git") {
        return None;
    }
    Some(
        fs::canonicalize(dir)
            .ok()
            .and_then(|path| path.to_str().map(str::to_owned))
            .unwrap_or_else(|| join(&[&cmd.dir, "."])),
    )
}

pub(super) fn found(
    source: &dyn PsSource,
    row: &ProcessRow,
    args: &[String],
    locks: Option<&[LockEntry]>,
) -> Option<FoundDaemon> {
    let cmd = command(args, source.platform())?;
    let common = common_dir(source, row.pid, &cmd)?;
    let root = Path::new(&common)
        .parent()
        .filter(|_| Path::new(&common).ends_with(".git"))?;
    let lock = join(&[&common, "squeal", "daemon-lifetime.lock"]);
    let holds_lock = holds_lifetime(source, row.pid, Path::new(&lock), locks);
    let exe = Path::new(&cmd.exe);
    // current_exe() may have been renamed. Its name alone cannot identify it.
    if holds_lock != Some(true) {
        if !exe.ends_with("squeal") {
            return None;
        }
        // A flattened `/usr/bin/env relative/bin/squeal` also looks like an
        // absolute path. Require the whole split prefix to name an executable.
        if source.platform() == PsPlatform::Darwin
            && cmd.exe.contains(' ')
            && !exe
                .metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        {
            return None;
        }
    }
    Some(FoundDaemon {
        row: row.clone(),
        root: Some(root.to_str()?.to_owned()),
        lock_wait_ms: cmd
            .foreground_wait
            .map_or(VACANT_LOCK_WAIT_MS, |ms| ms as f64),
        version: version(exe),
        script: cmd.exe,
        harness: Some("native".into()),
        plugins: None,
        marketplace: None,
        worktree_id: None,
        clone_id: Some(layout::clone_id_of(&common)),
        holds_lock,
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
