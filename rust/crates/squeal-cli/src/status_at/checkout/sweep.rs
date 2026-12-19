//! Only sweep native owners in this clone, never uncertain or foreign pids.
use super::*;
use squeal_ps::model::checkouts::marker::{lease_process_alive, owner_of};

use std::collections::BTreeSet;

pub(super) fn sweep(
    c: &Call,
    base: &Path,
    end: Instant,
    attempted: &mut BTreeSet<String>,
) -> Result<bool> {
    let namespace = host::pid_namespace();
    let reads = crate::lifecycle::checkout_reads(None, namespace.as_deref());
    for entry in fs::read_dir(base)? {
        let dir = entry?.path();
        if !private(&dir) || !private(&dir.join("run")) {
            continue;
        }
        let Some(id) = dir.join("tree").to_str().and_then(commit_identity) else {
            continue;
        };
        let pid = owner_of(&id.marker);
        if id.marker.daemon.is_some()
            && Path::new(&id.folder) == dir
            && private(&mailbox::inbox(&id))
            && (1.0..=i32::MAX as f64).contains(&pid.pid)
            && pid.pid.fract() == 0.
            && pid.start_time.is_some() == pid.pid_namespace.is_some()
            && lease_process_alive(pid, &reads.host) == Some(false)
            && crate::lifecycle::retire_dead(&c.root, &id, &reads.host, end, attempted)?
                == crate::lifecycle::DeadRetire::Retiring
        {
            return Ok(true);
        }
    }
    Ok(false)
}
