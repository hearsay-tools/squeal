//! 032-1085: what other worktrees of the clone store after this one has
//! listed. The writer rings each owner after a job, so this needs no clock and
//! no read of the store.
use super::*;

/// How many posts this worktree has seen.
pub(super) struct Later(u64);

impl Later {
    /// Before the first listing, which reads the store after this.
    pub fn new(pool: &Pool) -> Self {
        Self(pool.writer.stored().count())
    }

    pub fn tick(&mut self, pool: &Pool, e: &mut WorktreeEngine) {
        let now = pool.now();
        let board = pool.writer.stored();
        let count = board.count();
        if count != self.0 {
            if e.control().quiet {
                self.0 = count; // The listing that ends the rest looks for all.
            } else {
                let (posts, count) = board.since(self.0);
                self.0 = count;
                match posts {
                    None => e.stored_elsewhere(now, None),
                    Some(posts) => {
                        for post in &posts {
                            if *post.root != *e.worktree() {
                                e.stored_elsewhere(now, Some(&post.files));
                            }
                        }
                    }
                }
            }
        }
        e.take_later(now);
    }
}
