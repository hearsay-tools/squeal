//! 032-426: whether a daemon still owns a same-scope lease's worktree, for the
//! CLI's list and prune. The recorded probe alone sees an older native owner
//! as absent and a 032-436 lock as inconclusive. Ask the clone itself; only
//! absence confirmed by both probes frees a fresh lease.
use squeal_daemon::{
    launch::{self, Registration, Target},
    scratch::Scratch,
    socket::{self, Lifecycle},
};
use squeal_remote::lease::{Liveness, recorded_daemon_liveness};
use squeal_store::layout::{resolve_common_dir, worktree_id_for};
use std::{
    fs::{OpenOptions, TryLockError},
    io::{self, ErrorKind},
    os::unix::fs::OpenOptionsExt,
    path::Path,
    time::{Duration, Instant},
};

/// Each probe's whole exchange. A prune rechecks under the registry lock, so
/// a slow or busy clone costs at most this and reads as `Unknown`.
const PROBE: Duration = Duration::from_millis(1500);

pub(super) fn daemon_liveness(root: &Path, now: i64) -> Liveness {
    match recorded_daemon_liveness(root, now) {
        Liveness::Alive => Liveness::Alive,
        stable => combine(stable, native(root)),
    }
}

/// Alive if either owner is; absent only when both are confirmed absent.
fn combine(stable: Liveness, native: Liveness) -> Liveness {
    match (stable, native) {
        (Liveness::Alive, _) | (_, Liveness::Alive) => Liveness::Alive,
        (Liveness::Absent, Liveness::Absent) => Liveness::Absent,
        _ => Liveness::Unknown,
    }
}

/// The live layout's clone locks (`Namespace::Live` in squeal-daemon's scratch).
const LOCKS: [&str; 2] = ["daemon-launch.lock", "daemon-lifetime.lock"];

/// The clone daemon's view of `root`. It creates no store, lock or file in
/// the clone. Opening the clone's live layout makes the caller's private
/// runtime socket directory (`<runtime>/squeal`, mode 0700) when missing, as
/// every native client does. A removed root is `Unknown`: its clone, and so a
/// daemon that may still serve it, cannot be found, and the lease's heartbeat
/// decides. A present directory that no clone checks out is no daemon's
/// worktree, nor is a clone where no native daemon ever made its locks.
fn native(root: &Path) -> Liveness {
    let common = match resolve_common_dir(root) {
        Ok(Some(common)) => common,
        Ok(None) if root.try_exists().is_ok_and(|present| present) => return Liveness::Absent,
        _ => return Liveness::Unknown,
    };
    let Ok(id) = worktree_id_for(root) else {
        return Liveness::Unknown;
    };
    // A stable-only clone has its store but neither native lock. One lock
    // without the other is a start in progress; anything but a regular file
    // is not ours to judge.
    let dir = common.join("squeal");
    let present = LOCKS.map(|name| match dir.join(name).symlink_metadata() {
        Ok(m) if m.is_file() => Some(true),
        Err(e) if e.kind() == ErrorKind::NotFound => Some(false),
        _ => None,
    });
    match present {
        [Some(false), Some(false)] => return Liveness::Absent,
        [Some(true), Some(true)] => {}
        _ => return Liveness::Unknown,
    }
    let Ok(layout) = Scratch::open_live(root) else {
        return Liveness::Unknown;
    };
    let by = Instant::now() + PROBE;
    match socket::ping(&layout, by) {
        Ok(owner) if owner.lifecycle == Lifecycle::Ready => {
            match socket::call(&layout, &owner, &socket::Request::Stats, by) {
                Ok(Ok(stats)) => of_target(launch::target_state(&stats, &owner.incarnation, &id)),
                _ => Liveness::Unknown,
            }
        }
        Ok(_) => Liveness::Unknown,
        // No socket here: one in another runtime directory, or a daemon still
        // binding one, holds the clone's launch or lifetime lock.
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::ConnectionRefused) => {
            match (
                unlocked(layout.launch_lock()),
                unlocked(layout.lifetime_lock()),
            ) {
                (Ok(true), Ok(true)) => Liveness::Absent,
                _ => Liveness::Unknown,
            }
        }
        Err(_) => Liveness::Unknown,
    }
}

/// A registration, retiring or still starting, owns its root's leases.
fn of_target(target: io::Result<Target>) -> Liveness {
    match target {
        Ok(Target::Starting)
        | Ok(Target::Settled(Registration::Active(_) | Registration::Retiring(_))) => {
            Liveness::Alive
        }
        Ok(Target::Settled(Registration::Absent)) => Liveness::Absent,
        Err(_) => Liveness::Unknown,
    }
}

/// Whether no process holds the lock at `path` (a missing file is free). A
/// shared, non-blocking attempt, released at once, as the hook probe does.
/// Whether nobody holds the lock at `path`.
pub(crate) fn unlocked(path: io::Result<std::path::PathBuf>) -> io::Result<bool> {
    let file = match OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path?)
    {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(true),
        other => other?,
    };
    if !file.metadata()?.is_file() {
        return Err(ErrorKind::InvalidData.into());
    }
    match file.try_lock_shared() {
        Ok(()) => Ok(true),
        Err(TryLockError::WouldBlock) => Ok(false),
        Err(TryLockError::Error(e)) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use squeal_json::{Value, array, object};

    const SERVER: &str = "0123456789abcdef0123456789abcdef";
    const ID: &str = "0123456789abcdef";

    fn stats(phase: &str, registration: Value, intents: Value) -> Value {
        object!("server"=>SERVER,"roots"=>array![object!("worktree"=>ID,"phase"=>phase,"registration"=>registration)],"intents"=>intents)
    }
    fn state(stats: &Value) -> Liveness {
        of_target(launch::target_state(stats, SERVER, ID))
    }

    #[test]
    fn retiring_starting_and_active_registrations_own_their_leases() {
        let engine = Value::from("fedcba9876543210fedcba9876543210");
        let none: Value = array![];
        assert_eq!(
            state(&stats("active", engine.clone(), none.clone())),
            Liveness::Alive
        );
        assert_eq!(
            state(&stats("retiring", engine.clone(), none.clone())),
            Liveness::Alive
        );
        assert_eq!(
            state(&stats("starting", Value::Null, none.clone())),
            Liveness::Alive
        );
        // The startup intent was taken: still starting, whatever the row says.
        let pending = array![ID];
        assert_eq!(
            state(&object!("server"=>SERVER,"roots"=>array![],"intents"=>pending)),
            Liveness::Alive
        );
        assert_eq!(
            state(&object!("server"=>SERVER,"roots"=>array![],"intents"=>none.clone())),
            Liveness::Absent
        );
        // Another server's inventory or a malformed row proves nothing.
        assert_eq!(
            state(&object!("server"=>"other","roots"=>array![])),
            Liveness::Unknown
        );
        assert_eq!(
            state(&stats("quarantined", engine, none)),
            Liveness::Unknown
        );
    }

    #[test]
    fn only_two_confirmed_absences_free_a_lease() {
        use Liveness::*;
        for (stable, native, both) in [
            (Absent, Absent, Absent),
            (Absent, Unknown, Unknown),
            (Unknown, Absent, Unknown),
            (Unknown, Alive, Alive),
            (Absent, Alive, Alive),
            (Alive, Absent, Alive),
        ] {
            assert_eq!(combine(stable, native), both, "{stable:?} {native:?}");
        }
    }
}
