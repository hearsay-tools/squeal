//! 032-916: status says that the system refuses Squeal a file watch, what
//! that means and which limit to raise. The text stays until a later try
//! gets the watch.
use squeal_engine::assembly::WatchLimit;

pub(super) const TOPIC: &str = "watch-limit";

pub(super) fn text(limit: WatchLimit) -> String {
    let (what, raise) = match limit {
        WatchLimit::Watchers if cfg!(target_os = "macos") => (
            "The system refused Squeal a file watcher: there are too many open files, so no \
             folder of this worktree is watched.",
            "`ulimit -n 65536` before `squeal start`",
        ),
        WatchLimit::Watchers => (
            "The system refused Squeal a file watcher (EMFILE): the programs of this user hold \
             all that one user may have, so no folder of this worktree is watched.",
            "`sudo sysctl fs.inotify.max_user_instances=1024`",
        ),
        WatchLimit::Folders => (
            "The system refused Squeal a file watch (ENOSPC): the programs of this user watch as \
             many folders as one user may, so only a part of this worktree is watched.",
            "`sudo sysctl fs.inotify.max_user_watches=524288`",
        ),
    };
    format!(
        "{what} Squeal looks at all files every 30 s, and at once when an agent's hook or \
         `squeal status` asks. To see each edit at once, raise the limit: {raise}. Squeal \
         tries again by itself."
    )
}
