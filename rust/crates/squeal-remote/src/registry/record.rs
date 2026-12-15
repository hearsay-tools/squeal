//! The v1 record is an open object. Keep its original keys (including nested extensions)
//! in place and overlay only the fields this version understands.
use crate::provider::{
    MachineCapabilities, MachineLease, MachineRecord, MachineStatus, RemotePlaces, SLOT_PROVIDER,
    template_from_state,
};
use squeal_json::{Object, Value};

fn lease_of(v: &Value) -> Option<MachineLease> {
    Some(MachineLease {
        worktree_id: v["worktreeId"].as_str()?.into(),
        worktree_root: v["worktreeRoot"].as_str()?.into(),
        scope: v["scope"].as_str()?.into(),
        lease_seen_at: v["leaseSeenAt"].as_i64()?,
    })
}

/// Absence, unlike explicit null (or a malformed lease), means a pre-lease daemon.
pub fn with_defaults(v: &Value) -> Option<MachineRecord> {
    // A JS-only identifier must not be silently defaulted into some other group or
    // scope. Keep this v1 row opaque on rewrite rather than treating it as available.
    let ill_formed = |v: &Value| v.as_js_str().is_some_and(|s| !s.is_well_formed());
    if ["scope", "pool", "lastWorktreeId", "template"]
        .iter()
        .any(|k| ill_formed(&v[*k]))
        || ["worktreeId", "worktreeRoot", "scope"]
            .iter()
            .any(|k| ill_formed(&v["lease"][*k]))
    {
        return None;
    }
    let provider = v["provider"].as_str()?;
    let worktree_id = v["worktreeId"].as_str()?;
    let root = v["worktreeRoot"].as_str()?;
    let scope = v["scope"].as_str();
    let last_used_at = v["lastUsedAt"].as_i64()?;
    let status = MachineStatus::parse(v["status"].as_str()?)?;
    let lease = match v.get("lease") {
        Some(raw) => lease_of(raw),
        None if provider != SLOT_PROVIDER
            && matches!(status, MachineStatus::Awake | MachineStatus::Sleeping) =>
        {
            Some(MachineLease {
                worktree_id: worktree_id.into(),
                worktree_root: root.into(),
                scope: scope.unwrap_or_default().into(),
                lease_seen_at: last_used_at,
            })
        }
        None => None,
    };
    let places = &v["places"];
    let caps = &v["capabilities"];
    places.as_object()?;
    caps.as_object()?;
    Some(MachineRecord {
        provider: provider.into(),
        id: v["id"].as_str()?.into(),
        worktree_id: worktree_id.into(),
        worktree_root: root.into(),
        repository_key: v["repositoryKey"].as_str()?.into(),
        destination: v["destination"].as_str()?.into(),
        ssh_args: v["sshArgs"]
            .as_array()?
            .iter()
            .map(|arg| arg.as_str().map(String::from))
            .collect::<Option<_>>()?,
        places: RemotePlaces {
            node: places["node"].as_str().unwrap_or_default().into(),
            cache: places["cache"].as_str().unwrap_or_default().into(),
            tree: places["tree"].as_str().map(String::from),
        },
        capabilities: MachineCapabilities {
            has_git_repository: caps["hasGitRepository"].as_bool().unwrap_or_default(),
            sleep_on_idle: caps["sleepOnIdle"].as_bool().unwrap_or_default(),
            ephemeral_host_key: caps["ephemeralHostKey"].as_bool().unwrap_or_default(),
        },
        state: v.get("state").cloned(),
        scope: scope.map(String::from),
        status,
        created_at: v["createdAt"].as_i64()?,
        last_used_at,
        detached_at: v["detachedAt"].as_i64(),
        template: v["template"]
            .as_str()
            .map(String::from)
            .unwrap_or_else(|| template_from_state(provider, v.get("state"))),
        last_worktree_id: v["lastWorktreeId"].as_str().unwrap_or(worktree_id).into(),
        lease,
        pool: v["pool"].as_str().map(String::from),
        slot_index: crate::settings::whole(&v["slotIndex"]),
        original: v.as_object()?.clone(),
    })
}

fn nested(original: &Object, key: &str) -> Object {
    original
        .get(key)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}
fn optional(o: &mut Object, key: &str, value: Option<impl Into<Value>>) {
    if let Some(value) = value {
        o.insert(key, value);
    } else if o.get(key).is_some() {
        *o = o
            .iter()
            .filter(|(k, _)| *k != key)
            .map(|(k, v)| (k, v.clone()))
            .collect();
    }
}
fn lease_json(m: &MachineRecord) -> Value {
    let Some(lease) = &m.lease else {
        return Value::Null;
    };
    let mut o = nested(&m.original, "lease");
    o.insert("worktreeId", &lease.worktree_id);
    o.insert(
        "worktreeRoot",
        lease.worktree_root.to_string_lossy().as_ref(),
    );
    o.insert("scope", &lease.scope);
    o.insert("leaseSeenAt", lease.lease_seen_at);
    o.into()
}

fn connection(m: &MachineRecord, o: &mut Object) {
    o.insert("destination", &m.destination);
    o.insert("sshArgs", &m.ssh_args);
    let mut places = nested(o, "places");
    let mut caps = nested(o, "capabilities");
    for (name, value) in [("node", &m.places.node), ("cache", &m.places.cache)] {
        if m.original.is_empty()
            || !value.is_empty()
            || places.get(name).is_some_and(|v| v.as_str().is_some())
        {
            places.insert(name, value);
        }
    }
    optional(&mut places, "tree", m.places.tree.as_deref());
    for (name, value) in [
        ("hasGitRepository", m.capabilities.has_git_repository),
        ("sleepOnIdle", m.capabilities.sleep_on_idle),
        ("ephemeralHostKey", m.capabilities.ephemeral_host_key),
    ] {
        if m.original.is_empty() || value || caps.get(name).is_some_and(|v| v.as_bool().is_some()) {
            caps.insert(name, value);
        }
    }
    o.insert("places", places);
    o.insert("capabilities", caps);
    optional(o, "state", m.state.clone());
}
fn pool(m: &MachineRecord, o: &mut Object) {
    optional(o, "pool", m.pool.as_deref());
    optional(o, "slotIndex", m.slot_index.map(|n| n as i64));
}

/// New machines follow recordOf's field order, new slots slotRecord's. Read records
/// retain the order on disk; append legacy defaults before fields added by a later edit.
pub fn record_json(m: &MachineRecord) -> Value {
    let mut o = m.original.clone();
    let slot = m.provider == SLOT_PROVIDER;
    if !o.is_empty() {
        for name in ["template", "lastWorktreeId", "lease"] {
            o.insert(name, Value::Null);
        }
    }
    o.insert("provider", &m.provider);
    o.insert("id", &m.id);
    if slot {
        pool(m, &mut o);
    }
    o.insert("worktreeId", &m.worktree_id);
    o.insert("worktreeRoot", m.worktree_root.to_string_lossy().as_ref());
    o.insert("repositoryKey", &m.repository_key);
    if !slot {
        connection(m, &mut o);
    }
    optional(&mut o, "scope", m.scope.as_deref());
    o.insert("status", m.status.as_str());
    o.insert("createdAt", m.created_at);
    o.insert("lastUsedAt", m.last_used_at);
    if slot {
        o.insert("lease", lease_json(m));
        connection(m, &mut o);
    }
    o.insert("template", &m.template);
    o.insert("lastWorktreeId", &m.last_worktree_id);
    if !slot {
        o.insert("lease", lease_json(m));
        pool(m, &mut o);
    }
    optional(&mut o, "detachedAt", m.detached_at);
    o.into()
}
