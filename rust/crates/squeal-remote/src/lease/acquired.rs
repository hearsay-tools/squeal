use super::{LeaseOwner, MachineKey};
use crate::provider::{MachineRecord, SshTarget, shareable};

/// A newly acquired machine replaces a stale claim only while this worktree still owns it.
pub fn recording_acquired(
    rows: &mut Vec<MachineRecord>,
    mut record: MachineRecord,
    stale: Option<&MachineRecord>,
) {
    let key = MachineKey::of(&record);
    if let Some(before) = rows.iter().find(|m| key.matches(m)) {
        record.created_at = before.created_at;
    }
    let shared = shareable(&record.provider, record.capabilities);
    rows.retain(|m| {
        if m.provider != record.provider {
            return true;
        }
        let same_tree = !shared
            && !shareable(&m.provider, m.capabilities)
            && m.worktree_id == record.worktree_id;
        let replaced = stale.is_some_and(|s| s.id == m.id)
            && record.lease.as_ref().is_some_and(|l| {
                LeaseOwner {
                    worktree_id: &l.worktree_id,
                    scope: &l.scope,
                }
                .owns(m)
            });
        m.id != record.id && !same_tree && !replaced
    });
    rows.push(record);
}
pub fn retargeting(rows: &mut [MachineRecord], key: MachineKey<'_>, ssh: &SshTarget) {
    for m in rows.iter_mut().filter(|r| key.matches(r)) {
        m.destination.clone_from(&ssh.destination);
        m.ssh_args.clone_from(&ssh.args);
    }
}
pub fn same_target(a: &SshTarget, b: &SshTarget) -> bool {
    a.destination == b.destination && a.args == b.args
}
pub fn forgetting_machine(rows: &mut Vec<MachineRecord>, key: MachineKey<'_>) {
    rows.retain(|m| !key.matches(m));
}
