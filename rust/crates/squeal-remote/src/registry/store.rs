use super::{lock, record_json, with_defaults};
use crate::{
    presence::machine_scope,
    provider::{MachineLease, MachineRecord, MachineStatus},
};
use squeal_json::{Value, object, parse, to_string_pretty};
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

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
    // Do not assign new semantics to future statuses or discard a v1 record we can't type.
    opaque: Vec<(usize, Value)>,
}
fn v1(v: &Value) -> bool {
    [
        "provider",
        "id",
        "worktreeId",
        "worktreeRoot",
        "repositoryKey",
        "destination",
        "status",
    ]
    .iter()
    .all(|k| v[*k].as_js_str().is_some())
        && v["sshArgs"].as_array().is_some()
        && v["places"].as_object().is_some()
        && v["capabilities"].as_object().is_some()
        && ["createdAt", "lastUsedAt"]
            .iter()
            .all(|k| crate::settings::number(&v[*k]).is_some())
}

pub fn read_machines_at(path: &Path) -> Machines {
    let mut read = Machines {
        path: path.into(),
        ..Default::default()
    };
    let bytes = match fs::read(path) {
        Ok(data) => data,
        Err(e) => {
            if e.kind() != io::ErrorKind::NotFound {
                read.problem = Some(format!("could not be read: {e}"));
            }
            return read;
        }
    };
    let value = parse(&String::from_utf8_lossy(&bytes)).unwrap_or(Value::Null);
    let Some(rows) = value["machines"].as_array().filter(|_| value["v"] == 1) else {
        read.problem = Some("is not a remote machines file".into());
        return read;
    };
    for v in rows {
        if let Some(record) = with_defaults(v) {
            read.machines.push(record);
        } else if v1(v) {
            read.opaque
                .push((read.machines.len() + read.opaque.len(), v.clone()));
        }
    }
    read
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
            r.last_used_at = at;
        }
        if let Some(at) = self.detached_at {
            r.detached_at = Some(at);
        }
        let Some(status) = self.status else { return };
        r.status = status;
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
fn same(a: &MachineRecord, b: &MachineRecord) -> bool {
    a.provider == b.provider && a.worktree_id == b.worktree_id
}

pub fn forgetting_claim(rows: &mut Vec<MachineRecord>, claim: &MachineRecord) {
    rows.retain(|m| {
        !same(m, claim)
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
    pub fn read(self) -> Machines {
        read_machines_at(self.path)
    }

    /// Run on the caller's worker thread. One lock covers the read, decision and rename;
    /// the decision is returned only after publication. No provider I/O inside an edit.
    pub fn change<T>(self, edit: impl FnOnce(&mut Vec<MachineRecord>) -> T) -> io::Result<T> {
        let path = self.path;
        if let Some(parent) = path.parent() {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(parent)?;
        }
        let _lock = lock::locked(
            &path.with_added_extension("lock"),
            Duration::from_millis(lock::LOCK_WAIT_MS),
            self.cancelled,
        )?;
        let mut read = self.read();
        if self.aborted() {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "registry edit aborted",
            ));
        }
        let result = edit(&mut read.machines);
        let mut values: Vec<_> = read.machines.iter().map(record_json).collect();
        for (i, v) in read.opaque {
            values.insert(i.min(values.len()), v);
        }
        let text = to_string_pretty(&object! {"v"=>1_i64,"machines"=>values});
        let tmp = path.with_added_extension(format!("{}.tmp", lock::unique()));
        let mut f = lock::create(&tmp)?;
        let tmp = lock::Temporary(tmp);
        writeln!(f, "{text}")?;
        drop(f);
        fs::rename(&tmp.0, path)?;
        Ok(result)
    }
    pub fn record(self, record: MachineRecord) -> io::Result<()> {
        self.change(|rows| {
            rows.retain(|m| !same(m, &record));
            rows.push(record);
        })
    }
    pub fn update(self, key: &MachineRecord, patch: Patch) -> io::Result<()> {
        self.change(|rows| {
            for m in rows.iter_mut().filter(|m| same(m, key)) {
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
                !same(m, key)
                    || only_id.is_some_and(|id| m.id != id)
                    || (match_scope && m.scope != key.scope)
            })
        })
    }
    pub fn claim_for_use(self, key: &MachineRecord, at: i64) -> io::Result<Option<MachineRecord>> {
        let patch = Patch {
            status: Some(MachineStatus::Awake),
            last_used_at: Some(at),
            ..Default::default()
        };
        self.change(|rows| {
            let mut found = None;
            for m in rows.iter_mut().filter(|m| same(m, key)) {
                patch.apply(m);
                found = Some(m.clone());
            }
            found
        })
    }
}
