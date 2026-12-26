//! The containers of worktrees that git removed. Each one's engine closes its
//! own; what is here outlived a daemon that was killed (032-980).
use super::docker::Session;
use std::{io::ErrorKind, path::Path};

/// What git keeps of a linked worktree, `.git/worktrees/<name>`. It goes with a
/// removal, and stays when the worktree moves or its disk is not there.
pub(super) const GIT_LABEL: &str = "org.squeal.git";
const PS: &str = "--format={{.ID}}\t{{.Label \"org.squeal.pid\"}}\t{{.Label \"org.squeal.git\"}}";

/// Whether this was a worktree of the clone at `common`, and git removed it.
fn removed(git: &Path, common: &Path) -> bool {
    git.parent() == Some(&common.join("worktrees"))
        && common.is_dir()
        && git
            .symlink_metadata()
            .is_err_and(|e| e.kind() == ErrorKind::NotFound)
}

impl Session<'_, '_> {
    /// Only what no living process owns. A failure leaves them for the next
    /// launch: it says nothing about this one.
    pub(super) fn remove_leftovers(&self) {
        let opts = [
            "--all",
            "--no-trunc",
            "--filter=label=org.squeal.managed=true",
            PS,
        ];
        let Ok(listed) = self.probe("ps", &opts, &[]) else {
            return;
        };
        for line in listed.lines() {
            let mut fields = line.splitn(3, '\t');
            if let (Some(id), Some(owner), Some(git)) =
                (fields.next(), fields.next(), fields.next())
                && !super::manager::alive(owner)
                && removed(Path::new(git), &self.host.opts.common_dir)
            {
                let _ = self.remove(id);
            }
        }
    }
}
