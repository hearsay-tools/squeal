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

fn command(args: &[String], platform: PsPlatform, at: usize) -> Option<Command> {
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
            // Only join an absolute executable. A second absolute path is a
            // wrapper's operand, but a hyphen can be part of the install dir.
            if (!rest.is_empty() && !Path::new(first).is_absolute())
                || rest.iter().any(|s| s.starts_with('/'))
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
        let common = lock.parent()?.parent()?;
        // A flattened absolute operand must agree with the lock, not
        // borrow another clone's proof when the root cannot be resolved.
        if dir.is_absolute()
            && source.platform() == PsPlatform::Darwin
            && common != dir.join(".git")
        {
            return None;
        }
        return Some(common.to_str()?.to_owned());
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
    // /proc preserves NUL boundaries. Darwin's `ps` flattens both paths,
    // so a role word in the executable is not necessarily the actual verb.
    let platform = source.platform();
    let positions = match platform {
        PsPlatform::Linux => 1..2,
        PsPlatform::Darwin => 1..args.len(),
    };
    let candidates = positions.filter_map(|at| {
        let cmd = command(args, platform, at)?;
        identify(source, row, cmd, locks)
    });
    // A held descriptor proves the clone, not where the executable ends.
    // Prefer a real executable, then bundle evidence for a deleted install.
    // Keep the first tie: a later role word can belong to the root.
    candidates.reduce(|first, next| {
        if evidence(&next) > evidence(&first) {
            next
        } else {
            first
        }
    })
}

fn evidence(daemon: &FoundDaemon) -> (bool, bool, bool) {
    let exe = Path::new(&daemon.script);
    let name = exe.file_name().and_then(|s| s.to_str()).unwrap_or_default();
    (
        exe.is_absolute() && executable(exe),
        daemon.version.is_some(),
        name == "squeal" || name.starts_with("squeal-"),
    )
}

fn identify(
    source: &dyn PsSource,
    row: &ProcessRow,
    cmd: Command,
    locks: Option<&[LockEntry]>,
) -> Option<FoundDaemon> {
    let common = common_dir(source, row.pid, &cmd)?;
    let root = Path::new(&common)
        .parent()
        .filter(|_| Path::new(&common).ends_with(".git"))?;
    let lock = join(&[&common, "squeal", "daemon-lifetime.lock"]);
    let holds_lock = if Path::new(&cmd.dir).is_relative() {
        // Only a foreground root can be relative. Its sole link to this
        // clone is the descriptor, so require proof on that descriptor.
        if source.lifetime_lock_held(row.pid, Path::new(&lock)) != Some(true) {
            return None;
        }
        Some(true)
    } else {
        holds_lifetime(source, row.pid, Path::new(&lock), locks)
    };
    let exe = Path::new(&cmd.exe);
    // A renamed binary needs the exact clone's lock. Never inspect a
    // relative path in the observer's cwd to establish executable identity.
    if holds_lock != Some(true) && !exe.ends_with("squeal") {
        return None;
    }
    if source.platform() == PsPlatform::Darwin {
        if !exe.is_absolute() && cmd.exe != "squeal" && holds_lock != Some(true) {
            return None;
        }
        // A split prefix must name one executable, or have lock proof and
        // no separate launcher (e.g. /usr/bin/env followed by a script).
        if let Some((first, _)) = cmd.exe.split_once(' ')
            && !executable(exe)
            && (holds_lock != Some(true) || executable(Path::new(first)))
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

fn executable(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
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
