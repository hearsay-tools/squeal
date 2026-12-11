//! `consumers` rows (`toConsumer` in `src/core/store/repos/consumers.ts`).

use super::codec::{integer, integer_or_null, text};
use crate::{Snapshot, StoreError};

/// A harness session's agent in a worktree.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Consumer {
    pub worktree_id: String,
    pub session_id: String,
    pub agent_id: String,
}

/// A registered consumer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsumerRecord {
    pub consumer: Consumer,
    pub registered_at: i64,
    pub last_seen_at: i64,
    pub last_delivered_at: Option<i64>,
}

const COLUMNS: [&str; 6] = [
    "worktree_id",
    "session_id",
    "agent_id",
    "registered_at",
    "last_seen_at",
    "last_delivered_at",
];

/// The consumers registered in `worktree_id`, by session and agent (`consumers.list`).
pub fn consumers(s: &Snapshot<'_>, worktree_id: &str) -> Result<Vec<ConsumerRecord>, StoreError> {
    let tail = "WHERE worktree_id = ?1 ORDER BY session_id, agent_id";
    s.select("consumers", &COLUMNS, tail, [worktree_id])?
        .iter()
        .map(|row| {
            Ok(ConsumerRecord {
                consumer: Consumer {
                    worktree_id: text(s, row, "worktree_id")?,
                    session_id: text(s, row, "session_id")?,
                    agent_id: text(s, row, "agent_id")?,
                },
                registered_at: integer(s, row, "registered_at")?,
                last_seen_at: integer(s, row, "last_seen_at")?,
                last_delivered_at: integer_or_null(s, row, "last_delivered_at")?,
            })
        })
        .collect()
}
