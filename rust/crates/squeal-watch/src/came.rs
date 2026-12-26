//! 032-1013. Did a name come into a folder since a moment? The system tells of
//! each one while the call that makes it still runs, whoever makes it, and says
//! when it told less than all. So a name that nobody named here never came. That
//! holds where [`local`] is true. macOS names a change later: it proves nothing.
use std::collections::HashMap;
use std::path::Path;

/// More of them at once is a loss. They are forgotten when no run needs them.
const NAMES: usize = 16_384;

/// A count of what happened, not a time: the order is all that matters.
#[derive(Default)]
pub(super) struct Came {
    clock: u64,
    lost: u64,
    names: HashMap<String, u64>,
}

/// A disk may ignore case: one spelling stands for all of them.
fn fold(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

impl Came {
    pub fn tick(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    /// What is told from now on is after this, also if it happened before.
    pub fn mark(&self) -> u64 {
        self.clock
    }

    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn add(&mut self, path: &Path) {
        if self.names.len() == NAMES {
            self.lose();
        }
        let at = self.tick();
        self.names.insert(fold(path), at);
    }

    /// There may have been others.
    pub fn lose(&mut self) {
        self.names.clear();
        self.lost = self.tick();
    }

    pub fn forget(&mut self, until: u64) {
        self.names.retain(|_, at| *at > until);
    }

    pub fn since(&self, path: &Path, mark: u64) -> bool {
        self.lost > mark || self.names.get(&fold(path)).is_some_and(|at| *at > mark)
    }
}

#[cfg(not(target_os = "linux"))]
pub(super) fn local(_: &std::os::fd::OwnedFd) -> bool {
    false
}

/// Nothing changes this disk but through this kernel. On a shared or network
/// one another machine makes files that no event tells of.
#[cfg(target_os = "linux")]
pub(super) fn local(dir: &std::os::fd::OwnedFd) -> bool {
    const KNOWN: [u32; 9] = [
        0xEF53,      // ext2, ext3, ext4
        0x5846_5342, // XFS
        0x9123_683E, // Btrfs
        0x0102_1994, // tmpfs
        0x794C_7630, // overlayfs, a container's own
        0x2FC1_2FC1, // ZFS
        0xF2F5_2010, // F2FS
        0xCA45_1A4E, // bcachefs
        0x8584_58F6, // ramfs
    ];
    rustix::fs::fstatfs(dir).is_ok_and(|s| KNOWN.contains(&(s.f_type as u32)))
}
