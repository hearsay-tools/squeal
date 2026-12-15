use super::{lock, record_json, with_defaults};
use crate::{
    presence::machine_scope,
    provider::{MachineLease, MachineRecord, MachineStatus},
};
use squeal_json::{JsString, Value, object, parse, to_string_pretty};
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

const LOCK_WAIT: Duration = Duration::from_millis(lock::LOCK_WAIT_MS);
pub const MACHINES_FILE: &str = "remote-machines.json";
pub fn machines_path(xdg_state_home: Option<&Path>, home: &Path) -> PathBuf {
    xdg_state_home
        .filter(|p| p.is_absolute())
        .map_or_else(|| home.join(".local/state"), PathBuf::from)
        .join("squeal")
        .join(MACHINES_FILE)
}
#[derive(Debug, Default)]
pub struct Machines {
    pub path: PathBuf,
    pub machines: Vec<MachineRecord>,
    pub problem: Option<String>,
}

pub fn read_machines_at(path: &Path) -> Machines {
    read_registry(path).unwrap_or_else(|e| Machines {
        path: path.into(),
        problem: Some(format!("could not be read: {e}")),
        ..Default::default()
    })
}

fn read_registry(path: &Path) -> io::Result<Machines> {
    let mut read = Machines {
        path: path.into(),
        ..Default::default()
    };
    let bytes = match fs::read(path) {
        Ok(data) => data,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(read),
        Err(e) => return Err(e),
    };
    let value = parse(&String::from_utf8_lossy(&bytes)).unwrap_or(Value::Null);
    let Some(rows) = value["machines"]
        .as_array()
        .filter(|_| crate::settings::number(&value["v"]) == Some(1.))
    else {
        read.problem = Some("is not a remote machines file".into());
        return Ok(read);
    };
    read.machines = rows.iter().filter_map(with_defaults).collect();
    Ok(read)
}

#[derive(Default)]
pub struct Patch {
    pub status: Option<MachineStatus>,
    pub last_used_at: Option<i64>,
    pub detached_at: Option<i64>,
}
impl Patch {
    fn apply(&self, r: &mut MachineRecord) {
        if r.status == MachineStatus::Deleting {
            return;
        }
        if let Some(at) = self.last_used_at {
            r.last_used_at = at as f64;
        }
        if let Some(at) = self.detached_at {
            r.detached_at = Some(at as f64);
        }
        let Some(status) = &self.status else { return };
        r.status.clone_from(status);
        match status {
            MachineStatus::Detached => r.lease = None,
            MachineStatus::Awake => {
                r.last_worktree_id.clone_from(&r.worktree_id);
                r.lease = Some(MachineLease {
                    worktree_id: r.worktree_id.clone(),
                    worktree_root: r.worktree_root.clone(),
                    scope: machine_scope().into(),
                    lease_seen_at: r.last_used_at,
                });
            }
            _ => {}
        }
    }
}

/// A daemon has these two names before it has acquired (or even looked up) a machine.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WorktreeKey<'a> {
    pub provider: &'a JsString,
    pub worktree_id: &'a JsString,
}
impl<'a> From<&'a MachineRecord> for WorktreeKey<'a> {
    fn from(m: &'a MachineRecord) -> Self {
        Self {
            provider: &m.provider,
            worktree_id: &m.worktree_id,
        }
    }
}
impl WorktreeKey<'_> {
    fn matches(self, m: &MachineRecord) -> bool {
        self.provider == &m.provider && self.worktree_id == &m.worktree_id
    }
}

pub fn forgetting_claim(rows: &mut Vec<MachineRecord>, claim: &MachineRecord) {
    rows.retain(|m| {
        !WorktreeKey::from(claim).matches(m)
            || m.id != claim.id
            || m.scope != claim.scope
            || m.status != MachineStatus::Deleting
    });
}

#[derive(Clone, Copy)]
pub struct Registry<'a> {
    pub path: &'a Path,
    pub cancelled: Option<&'a AtomicBool>,
}
impl<'a> Registry<'a> {
    pub fn new(path: &'a Path) -> Self {
        Self {
            path,
            cancelled: None,
        }
    }
    pub fn cancellable(self, flag: &'a AtomicBool) -> Self {
        Self {
            cancelled: Some(flag),
            ..self
        }
    }
    pub fn aborted(self) -> bool {
        self.cancelled.is_some_and(|s| s.load(Ordering::Acquire))
    }
    fn ensure_active(self) -> io::Result<()> {
        if self.aborted() {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "registry edit aborted",
            ));
        }
        Ok(())
    }
    pub fn read(self) -> Machines {
        read_machines_at(self.path)
    }

    /// Run on the caller's worker thread. One lock covers the read, decision and rename;
    /// the decision is returned only after publication. No provider I/O inside an edit.
    pub fn change<T>(self, edit: impl FnOnce(&mut Vec<MachineRecord>) -> T) -> io::Result<T> {
        self.transaction(LOCK_WAIT, false, |rows| (true, edit(rows)))
    }

    /// A refused ownership edit must leave even the inode alone.
    pub(crate) fn try_change(
        self,
        edit: impl FnOnce(&mut Vec<MachineRecord>) -> bool,
    ) -> io::Result<bool> {
        self.try_change_within(LOCK_WAIT, edit)
    }

    pub(crate) fn try_change_within(
        self,
        wait: Duration,
        edit: impl FnOnce(&mut Vec<MachineRecord>) -> bool,
    ) -> io::Result<bool> {
        self.transaction(wait, false, |rows| {
            let accepted = edit(rows);
            (accepted, accepted)
        })
    }

    fn transaction<T>(
        self,
        wait: Duration,
        recover_invalid: bool,
        edit: impl FnOnce(&mut Vec<MachineRecord>) -> (bool, T),
    ) -> io::Result<T> {
        self.ensure_active()?;
        let path = self.path;
        if let Some(parent) = path.parent() {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(parent)?;
        }
        let _lock = lock::locked(&path.with_added_extension("lock"), wait, self.cancelled)?;
        let mut read = read_registry(path)?;
        if !recover_invalid && let Some(problem) = read.problem {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{} {problem}", path.display()),
            ));
        }
        self.ensure_active()?;
        let (commit, result) = edit(&mut read.machines);
        if !commit {
            return Ok(result);
        }
        let values: Vec<_> = read.machines.iter().map(record_json).collect();
        let text = to_string_pretty(&object! {"v"=>1_i64,"machines"=>values});
        let tmp = path.with_added_extension(format!("{}.tmp", lock::unique()));
        let mut f = lock::create(&tmp)?;
        let tmp = lock::Temporary(tmp);
        writeln!(f, "{text}")?;
        drop(f);
        self.ensure_active()?;
        fs::rename(&tmp.0, path)?;
        Ok(result)
    }
    pub fn record(self, record: MachineRecord) -> io::Result<()> {
        // Legacy record can recover a corrupt document, never a failed read.
        self.transaction(LOCK_WAIT, true, |rows| {
            rows.retain(|m| !WorktreeKey::from(&record).matches(m));
            rows.push(record);
            (true, ())
        })
    }
    pub fn update<'k>(self, key: impl Into<WorktreeKey<'k>>, patch: Patch) -> io::Result<()> {
        let key = key.into();
        self.change(|rows| {
            for m in rows.iter_mut().filter(|m| key.matches(m)) {
                patch.apply(m);
            }
        })
    }
    pub fn forget(
        self,
        key: &MachineRecord,
        only_id: Option<&str>,
        match_scope: bool,
    ) -> io::Result<()> {
        self.change(|rows| {
            rows.retain(|m| {
                !WorktreeKey::from(key).matches(m)
                    || only_id.is_some_and(|id| m.id != id)
                    || (match_scope && m.scope != key.scope)
            })
        })
    }
    pub fn claim_for_use<'k>(
        self,
        key: impl Into<WorktreeKey<'k>>,
        at: i64,
    ) -> io::Result<Option<MachineRecord>> {
        let key = key.into();
        let patch = Patch {
            status: Some(MachineStatus::Awake),
            last_used_at: Some(at),
            ..Default::default()
        };
        self.change(|rows| {
            let mut found = None;
            for m in rows.iter_mut().filter(|m| key.matches(m)) {
                patch.apply(m);
                found = Some(m.clone());
            }
            found
        })
    }
}
