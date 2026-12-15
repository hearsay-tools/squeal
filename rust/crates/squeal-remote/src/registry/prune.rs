//! The first edit of a prune: apply only observations which still stand under the lock.
use crate::{
    lease::{MachineKey, is_slot},
    provider::MachineRecord,
};
use std::collections::{HashMap, HashSet};

fn as_read(now: &MachineRecord, read: &MachineRecord) -> bool {
    match (&now.lease, &read.lease) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            a.worktree_id == b.worktree_id
                && a.scope == b.scope
                && a.lease_seen_at == b.lease_seen_at
        }
        _ => false,
    }
}
pub fn dropping_slots(
    rows: &mut Vec<MachineRecord>,
    expired: &[MachineRecord],
) -> Vec<MachineRecord> {
    let mut removed = vec![];
    rows.retain(|m| {
        let drop = is_slot(m)
            && expired
                .iter()
                .any(|r| MachineKey::of(r).matches(m) && m.pool == r.pool && as_read(m, r));
        if drop {
            removed.push(m.clone());
        }
        !drop
    });
    removed
}
pub fn claiming(
    rows: &mut [MachineRecord],
    records: &[MachineRecord],
    scope: Option<&str>,
    expired: &[MachineRecord],
) {
    let ids: HashSet<_> = records
        .iter()
        .map(|m| (&m.provider, &m.worktree_id, &m.id))
        .collect();
    let stale: HashMap<_, _> = expired.iter().map(|m| ((&m.provider, &m.id), m)).collect();
    for m in rows {
        if m.lease.is_some()
            && stale
                .get(&(&m.provider, &m.id))
                .is_some_and(|r| as_read(m, r))
        {
            m.lease = None;
        }
        if m.scope.is_none() && ids.contains(&(&m.provider, &m.worktree_id, &m.id)) {
            m.scope = scope.map(String::from);
        }
    }
}
