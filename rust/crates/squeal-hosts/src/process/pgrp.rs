use rustix::io::Errno;
use rustix::process::{Pid, WaitId, WaitIdOptions, waitid};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GroupMembership {
    EmptyOrOnlyLeader,
    HasOtherMember,
    Unknown,
}

pub(super) fn membership(leader: Pid) -> GroupMembership {
    members(leader, list_group)
}

pub(super) fn members(
    leader: Pid,
    mut list: impl FnMut(Pid, &mut [i32]) -> Option<usize>,
) -> GroupMembership {
    let mut pids = vec![0; 16];
    loop {
        let capacity = std::mem::size_of_val(pids.as_slice());
        let Some(bytes) = list(leader, &mut pids) else {
            return GroupMembership::Unknown;
        };
        if bytes == capacity {
            if pids.try_reserve(pids.len()).is_err() {
                return GroupMembership::Unknown;
            }
            pids.resize(pids.len() * 2, 0);
            continue;
        }
        if bytes > capacity || !bytes.is_multiple_of(size_of::<i32>()) {
            return GroupMembership::Unknown;
        }
        return if pids[..bytes / size_of::<i32>()]
            .iter()
            .any(|&pid| pid != leader.as_raw_nonzero().get())
        {
            GroupMembership::HasOtherMember
        } else {
            GroupMembership::EmptyOrOnlyLeader
        };
    }
}

// Only Darwin has the zombie-only EPERM exception.
#[cfg(not(target_os = "macos"))]
fn list_group(_: Pid, _: &mut [i32]) -> Option<usize> {
    None
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
fn list_group(leader: Pid, pids: &mut [i32]) -> Option<usize> {
    const PROC_PGRP_ONLY: u32 = 2;
    #[link(name = "proc")]
    unsafe extern "C" {
        fn proc_listpids(kind: u32, pgid: u32, buffer: *mut i32, size: i32) -> i32;
        fn __error() -> *mut i32;
    }
    let size = i32::try_from(std::mem::size_of_val(pids)).ok()?;
    // SAFETY: __error points to this thread's errno. The aligned, writable
    // pid_t slice spans exactly size bytes. libproc also returns 0 on error.
    unsafe {
        let errno = __error();
        *errno = 0;
        let bytes = proc_listpids(
            PROC_PGRP_ONLY,
            leader.as_raw_nonzero().get() as u32,
            pids.as_mut_ptr(),
            size,
        );
        if bytes == 0 && *errno != 0 {
            None
        } else {
            bytes.try_into().ok()
        }
    }
}

pub(super) fn exited(pid: Pid, options: WaitIdOptions) -> Result<bool, Errno> {
    rustix::io::retry_on_intr(|| {
        waitid(
            WaitId::Pid(pid),
            WaitIdOptions::EXITED | WaitIdOptions::NOWAIT | options,
        )
    })
    .map(|status| status.is_some())
}

pub(super) fn caller(
    pid: Pid,
    result: Result<(), Errno>,
    probe: impl FnOnce(Pid) -> GroupMembership,
) -> Result<(), Errno> {
    signal(pid, result, || ending(pid), probe)
}

/// macOS refuses the signal some moments before it tells of the exit (032-1029).
fn ending(pid: Pid) -> bool {
    (0..100).any(|n| {
        if n > 0 {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        exited(pid, WaitIdOptions::NOHANG) == Ok(true)
    })
}

pub(super) fn cleanup(
    pid: Pid,
    observed: Result<bool, Errno>,
    result: Result<(), Errno>,
    probe: impl FnOnce(Pid) -> GroupMembership,
    errors: &mut Vec<String>,
) {
    match observed {
        Ok(true) => {}
        Ok(false) => errors.push(format!("waitid {pid}: no exit status")),
        Err(e) => errors.push(format!("waitid {pid}: {e}")),
    }
    if let Err(e) = signal(pid, result, || observed == Ok(true), probe) {
        errors.push(format!("killpg {pid} during cleanup: {e}"));
    }
}

fn signal(
    pid: Pid,
    result: Result<(), Errno>,
    observed_exit: impl FnOnce() -> bool,
    probe: impl FnOnce(Pid) -> GroupMembership,
) -> Result<(), Errno> {
    match result {
        Err(Errno::SRCH) => Ok(()),
        // The caller holds the child lock; the waiter owns the unreaped child.
        // Never retry the signal or probe an unpinned process group.
        Err(Errno::PERM) if observed_exit() && probe(pid) == GroupMembership::EmptyOrOnlyLeader => {
            Ok(())
        }
        other => other,
    }
}
