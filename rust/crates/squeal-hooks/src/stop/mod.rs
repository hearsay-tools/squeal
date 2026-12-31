//! Stop policy (032-94). One fresh snapshot per step, no retained transaction or service lane.
//! Times are ms on a monotonic timeline anchored at entry epoch (see NOTES.md).

mod fast;
mod idle;
mod required;
mod slow;

pub use fast::*;
pub use idle::*;
pub use required::*;
pub use slow::*;

use crate::{Generation, Harness};
use squeal_json::JsString;

/// The slot is consumer-local. `generation` is the enclosing scratch fence, not a TS slot field.
pub struct Record<'a> {
    pub generation: &'a Generation,
    pub registered_ms: u64,
    pub harness: Harness,
    pub version: &'a str,
}

impl Record<'_> {
    pub fn matches(&self, expected: &Record<'_>) -> bool {
        self.generation == expected.generation
            && self.registered_ms == expected.registered_ms
            && self.harness == expected.harness
            && self.version == expected.version
    }
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Daemon {
    #[default]
    Up,
    Starting,
    Down,
    StoppedByRequest,
}

/// No edit is proven only at the registration revision. Supply the *recorded* scan match,
/// not a heartbeat. Clean HEAD comes from a bounded status read followed by a HEAD read.
#[derive(Default)]
pub struct Edits<'a> {
    pub since: Option<u64>,
    pub same_scanned_daemon: bool,
    pub registered_head: Option<&'a str>,
    pub clean_head: Option<&'a str>,
}

#[derive(Default)]
pub struct View<'a> {
    /// Per-consumer turn fence, not a revision or a timestamp. Rotate even on same-ms prompts.
    pub turn: u64,
    pub idle: bool,
    pub handoff_ms: Option<u64>,
    pub holds: u64,
    pub revision: u64,
    pub edits: Edits<'a>,
    pub daemon: Daemon,
    pub endpoint: bool,
    /// A runner stopped listing, and the session has not heard it.
    pub runner_untold: bool,
}

impl View<'_> {
    pub fn needs_tree(&self) -> bool {
        self.edits.since == Some(self.revision)
            && !self.edits.same_scanned_daemon
            && self.edits.registered_head.is_some()
    }

    pub fn unchanged(&self) -> bool {
        (self.edits.since == Some(self.revision) && self.edits.same_scanned_daemon)
            || (self.needs_tree() && self.edits.registered_head == self.edits.clean_head)
    }
}

/// Return the lane now. Sleep outside the service and resume with the original state.
#[derive(Debug, PartialEq, Eq)]
pub struct Pending {
    pub by_ms: u64,
    pub retry_ms: u32,
}

fn pending(now: u64, by_ms: u64, interval: u32) -> Pending {
    debug_assert!(now < by_ms && interval <= crate::MAX_POLL_MS);
    Pending {
        by_ms,
        retry_ms: (by_ms - now).min(u64::from(interval)) as u32,
    }
}

fn suffix(command: &JsString, args: &str) -> JsString {
    let mut result = command.clone();
    result.push_str(args);
    result
}

impl Reason<'_> {
    /// Non-group command, if any. See `Hold::commands` for group remedies.
    pub fn command(&self, command: &JsString) -> Option<JsString> {
        let args = match self {
            Self::FullSuite => " run --all",
            Self::Code => " code --changed",
            Self::Lint
            | Self::Required(Hold {
                cause:
                    Cause::Failed {
                        blocking_lint: true,
                        ..
                    },
                ..
            }) => " lint --changed",
            _ => return None,
        };
        Some(suffix(command, args))
    }
}

impl Report<'_> {
    pub fn stopped_command(&self, command: &JsString) -> Option<JsString> {
        self.stopped_notice.then(|| suffix(command, " start"))
    }
}
