//! The git identity fields of a status snapshot (`statusIdentity` in
//! `src/core/status/identity.ts`): `head`, `dirty`, `dirtyObservedAt` and, once `HEAD` moved past
//! the latest revision, `headMovedSince`.

use std::io;
use std::path::Path;

use squeal_json::{Object, Value};
use squeal_store::repos::Revision;

use crate::git_head::read_git_head;
use crate::view::DaemonView;

/// The commit beside the latest revision, as the status header reads it (`RevisionCommit`);
/// row 032-13 computes it, row 032-08 passes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisionCommit {
    pub head: Option<String>,
    pub since_head: i64,
    pub dirty: bool,
}

/// `StatusIdentity`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusIdentity {
    pub head: Option<String>,
    pub dirty: Option<bool>,
    pub dirty_observed_at: Option<i64>,
    pub head_moved_since: Option<i64>,
}

impl StatusIdentity {
    /// The fields as the snapshot spreads them, in order.
    pub fn fields(&self) -> Vec<(&'static str, Value)> {
        let mut fields = vec![
            ("head", Value::from(self.head.as_deref())),
            ("dirty", Value::from(self.dirty)),
            ("dirtyObservedAt", Value::from(self.dirty_observed_at)),
        ];
        if let Some(since) = self.head_moved_since {
            fields.push(("headMovedSince", Value::from(since)));
        }
        fields
    }

    pub fn to_json(&self) -> Value {
        Value::Object(Object::from_iter(self.fields()))
    }
}

/// `statusIdentity`: `HEAD` from the git dir while no revision is recorded; a `HEAD` other than
/// the recorded one has moved, and its dirty flag is not known; without a live daemon the dirty
/// flag is not known either.
pub fn status_identity(
    root: &Path,
    latest: Option<&Revision>,
    commit: Option<&RevisionCommit>,
    daemon: &DaemonView,
) -> io::Result<StatusIdentity> {
    let live = read_git_head(root)?;
    let unknown = |head: Option<String>, moved: Option<i64>| StatusIdentity {
        head,
        dirty: None,
        dirty_observed_at: None,
        head_moved_since: moved,
    };
    let Some(latest) = latest else {
        return Ok(unknown(live, None));
    };
    let recorded = commit
        .and_then(|c| c.head.clone())
        .or_else(|| latest.head.clone());
    if live.is_some() && live != recorded {
        return Ok(unknown(live, Some(latest.number)));
    }
    if !daemon.is_alive() {
        return Ok(unknown(recorded, None));
    }
    Ok(StatusIdentity {
        head: recorded,
        dirty: Some(commit.map_or(latest.dirty, |c| c.dirty)),
        dirty_observed_at: Some(latest.number),
        head_moved_since: None,
    })
}
