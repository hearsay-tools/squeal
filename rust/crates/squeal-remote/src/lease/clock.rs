use crate::provider::{MachineLease, MachineRecord, probe_root};
use squeal_presence::{Probes, System, lock_file_for};
use squeal_store::{
    ReadOptions, StoreKind,
    layout::{StorePaths, resolve_common_dir, worktree_id_for},
    read_with,
    repos::{worktree, worktree_liveness},
};
use std::{fs, io::ErrorKind, path::Path, time::Duration};

pub const HEARTBEAT_MS: i64 = 60_000;
pub const LEASE_TTL_MS: i64 = 10 * HEARTBEAT_MS;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Liveness {
    Alive,
    Absent,
    Unknown,
}

/// A late daemon may still hold its SQLite lock. Only confirmed absence frees a fresh lease.
pub fn recorded_daemon_liveness(root: &Path, now: i64) -> Liveness {
    let common = match resolve_common_dir(root) {
        Ok(Some(p)) => p,
        Ok(None) => return Liveness::Absent,
        Err(_) => return Liveness::Unknown,
    };
    let Ok(id) = worktree_id_for(root) else {
        return Liveness::Unknown;
    };
    let db = StorePaths::of(&common).store;
    let options = ReadOptions {
        busy_timeout: Duration::from_millis(100),
        ..ReadOptions::ONCE
    };
    match fs::symlink_metadata(&db) {
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(_) => return Liveness::Unknown,
        Ok(_) => match read_with(&db, StoreKind::Main, options, |s| worktree(s, &id)) {
            Ok(row) if worktree_liveness(row.as_ref(), now as f64).is_alive() => {
                return Liveness::Alive;
            }
            Ok(_) => {}
            Err(_) => return Liveness::Unknown,
        },
    }
    let lock = lock_file_for(&common.to_string_lossy(), &id);
    match fs::symlink_metadata(&lock) {
        Err(e) if e.kind() == ErrorKind::NotFound => Liveness::Absent,
        Ok(_) if System.lock_free(&lock) => Liveness::Absent,
        _ => Liveness::Unknown,
    }
}

#[derive(Clone, Copy)]
pub struct LeaseClock<'a> {
    pub now: i64,
    pub here: &'a str,
    pub daemon_live: &'a dyn Fn(&Path) -> Liveness,
}
impl LeaseClock<'_> {
    pub fn owner<'a>(&'a self, worktree_id: &'a str) -> LeaseOwner<'a> {
        LeaseOwner {
            worktree_id,
            scope: self.here,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct LeaseOwner<'a> {
    pub worktree_id: &'a str,
    pub scope: &'a str,
}
impl LeaseOwner<'_> {
    pub fn owns(self, m: &MachineRecord) -> bool {
        !self.scope.is_empty()
            && m.lease
                .as_ref()
                .is_some_and(|l| l.scope == self.scope && l.worktree_id == self.worktree_id)
    }
    pub(super) fn lease(self, root: &Path, at: i64) -> MachineLease {
        MachineLease {
            worktree_id: self.worktree_id.into(),
            worktree_root: root.to_string_lossy().as_ref().into(),
            scope: self.scope.into(),
            lease_seen_at: at as f64,
        }
    }
}
pub fn lease_expired(lease: &MachineLease, clock: LeaseClock<'_>) -> bool {
    if !lease.scope.is_empty() && lease.scope == clock.here {
        match probe_root(&lease.worktree_root, clock.daemon_live) {
            Liveness::Alive => return false,
            Liveness::Absent => return true,
            Liveness::Unknown => {}
        }
    }
    clock.now as f64 - lease.lease_seen_at > LEASE_TTL_MS as f64
}
pub fn held_by<'a>(record: &'a MachineRecord, clock: LeaseClock<'_>) -> Option<&'a MachineLease> {
    record.lease.as_ref().filter(|l| !lease_expired(l, clock))
}
