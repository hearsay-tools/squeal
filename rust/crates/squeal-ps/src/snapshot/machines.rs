//! `readMachinesAt` (`runner-host/remote/machines-store.ts`) as `squeal ps` reads it, and
//! `machineOf` (`snapshot-shape.ts`): the tracked machine a remote runner host's `ssh` reaches
//! (spec 026 D12.2, row 026-20). Only the fields `machineOf` reads are kept; the defaults
//! `withDefaults` adds (`template`, `lastWorktreeId`, `lease`) change none of them.

use std::fs;
use std::io::ErrorKind;

use squeal_json::{JsString, Value};

/// `SLOT_PROVIDER` (`provider.ts`): a slot record is a lease, never a machine a host runs on.
const SLOT_PROVIDER: &str = "slot";

/// The fields of a `MachineRecord` that `machineOf` reads. Texts come from `JSON.parse`.
#[derive(Debug, Clone, PartialEq)]
pub struct MachineRecord {
    pub provider: JsString,
    pub id: JsString,
    pub worktree_id: JsString,
    pub destination: JsString,
    pub status: JsString,
}

/// `PsRunnerHost["machine"]`.
#[derive(Debug, Clone, PartialEq)]
pub struct PsMachine {
    pub provider: JsString,
    pub id: JsString,
    pub state: JsString,
}

/// `readMachinesAt(path).machines`: none when the file is missing, unreadable or not a remote
/// machines file (`{"v": 1, "machines": [...]}`); each entry that `isMachineRecord` accepts.
pub fn read_machines_at(path: &str) -> Vec<MachineRecord> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Vec::new(),
        Err(_) => return Vec::new(),
    };
    // `readFileSync(path, "utf8")` decodes invalid bytes as U+FFFD.
    let Ok(value) = squeal_json::parse(&String::from_utf8_lossy(&bytes)) else {
        return Vec::new();
    };
    let Some(file) = value.as_object() else {
        return Vec::new();
    };
    let one = file
        .get("v")
        .is_some_and(|v| matches!(v, Value::Int(1)) || matches!(v, Value::Real(x) if *x == 1.0));
    let Some(machines) = file
        .get("machines")
        .and_then(Value::as_array)
        .filter(|_| one)
    else {
        return Vec::new();
    };
    machines.iter().filter_map(machine_record).collect()
}

/// `isMachineRecord`: every field it checks of its type.
fn machine_record(value: &Value) -> Option<MachineRecord> {
    let o = value.as_object()?;
    let text = |key: &str| o.get(key).and_then(Value::as_js_str).cloned();
    let record = |key: &str| o.get(key).and_then(Value::as_object).is_some();
    let number = |key: &str| matches!(o.get(key), Some(Value::Int(_) | Value::Real(_)));
    let (provider, id, worktree_id) = (text("provider")?, text("id")?, text("worktreeId")?);
    text("worktreeRoot")?;
    text("repositoryKey")?;
    let destination = text("destination")?;
    o.get("sshArgs").and_then(Value::as_array)?;
    if !record("places") || !record("capabilities") {
        return None;
    }
    let status = text("status")?;
    if !number("createdAt") || !number("lastUsedAt") {
        return None;
    }
    Some(MachineRecord {
        provider,
        id,
        worktree_id,
        destination,
        status,
    })
}

/// `machineOf(records, target, worktreeId)`: the record of `target`, of the daemon's worktree
/// when one has it, else the first; none for a local host or a destination no record names.
pub fn machine_of(
    records: &[MachineRecord],
    target: Option<&str>,
    worktree_id: Option<&str>,
) -> Option<PsMachine> {
    let target = JsString::from(target?);
    let reached: Vec<&MachineRecord> = records
        .iter()
        .filter(|m| m.provider != SLOT_PROVIDER && m.destination == target)
        .collect();
    let own = worktree_id.map(JsString::from);
    let record = reached
        .iter()
        .find(|m| own.as_ref() == Some(&m.worktree_id))
        .or_else(|| reached.first())?;
    Some(PsMachine {
        provider: record.provider.clone(),
        id: record.id.clone(),
        state: record.status.clone(),
    })
}
