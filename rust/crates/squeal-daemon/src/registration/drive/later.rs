//! 032-1085: what other worktrees of the clone store after this one has
//! listed. The writer rings each owner after a job, so this needs no clock and
//! no read of the store.
use super::*;

/// One hook asks twice, and compares the two answers. A listing in between
/// would withdraw the first, so it waits until the hook has surely ended.
const AFTER_HOOK_MS: u64 = 500;

pub(super) struct Later {
    /// How many posts this worktree has seen.
    seen: u64,
    /// The last hook that asked at rest.
    hook: Option<u64>,
}

impl Later {
    /// Before the first listing, which reads the store after this.
    pub fn new(pool: &Pool) -> Self {
        Self {
            seen: pool.writer.stored().count(),
            hook: None,
        }
    }

    pub fn hook(&mut self, now: u64) {
        self.hook = Some(now);
    }
    /// The rest is not to be slept through until then.
    pub fn waits(&self) -> bool {
        self.hook.is_some()
    }

    /// True: a rest has ended, because this worktree is in use.
    pub fn tick(&mut self, pool: &Pool, e: &mut WorktreeEngine) -> bool {
        let now = pool.now();
        let board = pool.writer.stored();
        let count = board.count();
        if count != self.seen {
            let (posts, count) = board.since(self.seen);
            self.seen = count;
            match posts {
                None => e.stored_elsewhere(now, None, false),
                Some(posts) => {
                    for post in &posts {
                        if *post.root != *e.worktree() {
                            if let Some(started) = post.started {
                                e.claims_elsewhere(now, &post.root, &post.files, started);
                            } else {
                                e.stored_elsewhere(now, Some(&post.files), post.more);
                            }
                        }
                    }
                }
            }
        }
        e.take_later(now);
        let ended = |at: u64| now >= at.saturating_add(AFTER_HOOK_MS);
        self.hook.take_if(|at| ended(*at)).is_some() && e.look_after_rest()
    }
}
