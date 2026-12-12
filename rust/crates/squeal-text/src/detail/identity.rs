//! `src/core/status/identity.ts`: the revision line's value (`statusRevisionText`, with
//! `revisionText` of `state/revision-commit.ts`) and the worktree line (`worktreeLine`). The Git
//! reads beside them (`statusIdentity`, `readRevisionCommit`) are `squeal-status`'.

use squeal_json::{JsString, Value};

use crate::daemon::Daemon;
use crate::decode::{Decoded, Fields, boolean, number, text};
use crate::js;
use crate::js::num;

/// `RevisionCommit`.
#[derive(Debug, Clone, PartialEq)]
pub struct RevisionCommit {
    pub head: Option<JsString>,
    pub since_head: f64,
    pub dirty: bool,
}

impl RevisionCommit {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(RevisionCommit {
            head: f.nullable("head", text)?,
            since_head: f.req("sinceHead", number)?,
            dirty: f.req("dirty", boolean)?,
        })
    }
}

/// `revisionText(revision, commit)`: `79 · 1bc146f0 + 3, dirty`; the number alone without a
/// commit.
pub fn revision_text(revision: f64, commit: Option<&RevisionCommit>) -> JsString {
    let Some((head, c)) = commit.and_then(|c| c.head.as_ref().map(|h| (h, c))) else {
        return num(revision).into();
    };
    let dirty = if c.dirty { ", dirty" } else { "" };
    js![
        num(revision),
        " · ",
        head.slice(0, 8),
        " + ",
        num(c.since_head),
        dirty
    ]
}

/// The snapshot's Git identity fields and what the two lines read beside them.
#[derive(Debug, Clone, PartialEq)]
pub struct IdentityView {
    pub revision: f64,
    pub commit: Option<RevisionCommit>,
    pub head: Option<JsString>,
    pub dirty: Option<bool>,
    /// `dirtyObservedAt?: number | null`, `None` for either.
    pub dirty_observed_at: Option<f64>,
    pub head_moved_since: Option<f64>,
    pub worktree_root: JsString,
    pub daemon: Daemon,
}

impl IdentityView {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(IdentityView {
            revision: f.req("revision", number)?,
            commit: f.opt("commit", RevisionCommit::decode)?,
            head: f.nullable("head", text)?,
            dirty: f.nullable("dirty", boolean)?,
            dirty_observed_at: f.opt_nullable("dirtyObservedAt", number)?,
            head_moved_since: f.opt("headMovedSince", number)?,
            worktree_root: f.req("worktreeRoot", text)?,
            daemon: f.req("daemon", Daemon::decode)?,
        })
    }
}

/// `statusRevisionText(s)`: `1 · f512f5c3 + 0`, `+ 0` once `HEAD` moved after the revision,
/// `, dirty not known` while the dirty flag is.
pub fn status_revision_text(s: &IdentityView) -> JsString {
    let moved = s.head_moved_since.is_some();
    if s.commit.is_none() && !moved {
        return revision_text(s.revision, None);
    }
    let since_head = if moved {
        0.0
    } else {
        s.commit.as_ref().map_or(0.0, |c| c.since_head)
    };
    let commit = RevisionCommit {
        head: s.head.clone(),
        since_head,
        dirty: s.dirty == Some(true),
    };
    let text = revision_text(s.revision, Some(&commit));
    if s.dirty.is_none() && s.head.is_some() {
        js![text, ", dirty not known"]
    } else {
        text
    }
}

/// `worktreeLine(s)`: `Worktree: <root> (HEAD 1bc146f, clean at revision 4)`.
pub fn worktree_line(s: &IdentityView) -> JsString {
    js![
        "Worktree: ",
        s.worktree_root,
        " (HEAD ",
        short_commit(s.head.as_ref()),
        ", ",
        dirty_text(s),
        ")"
    ]
}

fn dirty_text(s: &IdentityView) -> String {
    if let Some(dirty) = s.dirty {
        let word = if dirty { "dirty" } else { "clean" };
        return format!(
            "{word} at revision {}",
            num(s.dirty_observed_at.unwrap_or(s.revision))
        );
    }
    let alive = s.daemon.is_alive();
    let down = match &s.daemon {
        Daemon::Down(d) if d.heartbeat_late.is_some() => "the daemon's heartbeat is late",
        _ => "no daemon is validating",
    };
    if let Some(since) = s.head_moved_since {
        let reason = if alive {
            " until the next pass".to_owned()
        } else {
            format!(": {down}")
        };
        return format!(
            "moved since revision {}; dirty state not known{reason}",
            num(since)
        );
    }
    if alive {
        "dirty state not known: no revision recorded yet".to_owned()
    } else {
        format!("dirty state not known: {down}")
    }
}

/// `shortCommit(commit)`: its first 7 code units, or `no commit`.
pub fn short_commit(commit: Option<&JsString>) -> JsString {
    commit.map_or_else(|| "no commit".into(), |c| c.slice(0, 7))
}
