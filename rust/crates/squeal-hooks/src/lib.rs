//! Private hook exchange (032-83). See NOTES.md for the JS grammar and daemon boundary.
//! No transport, raw shell inputs, delivery decisions or consumer state here.

mod codec;
mod traits;

pub use codec::Error;
use squeal_json::JsString;
pub use traits::{Harness, Traits, WaitingStop};

pub const VERSION: i64 = 1;
pub const MAX_REQUEST_BYTES: usize = 192 * 1024;
pub const MAX_REPLY_BYTES: usize = 1024 * 1024;
pub const MAX_WAIT_MS: u32 = 3_540_000;
pub const MAX_POLL_MS: u32 = 1_000;

/// The enclosing daemon request separately pins clone, server, root and engine registration.
/// Never print raw requests, answers or tokens in diagnostics.
#[derive(Clone, PartialEq, Eq)]
pub struct Hook<A = Action> {
    pub harness: Harness,
    pub session: JsString,
    pub agent: JsString,
    pub action: A,
}

/// Server-issued IDs. Not timestamps. A wait can lead to a report but cannot acknowledge it.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct WaitId(pub String);
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ReportId(pub String);
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Generation(pub String);

#[derive(Clone, PartialEq, Eq)]
pub enum Action {
    Prepare(Box<Prepare>),
    /// Pi only. The host already accepted this exact, non-null generation's header.
    PrepareHanded(Box<Prepare>),
    /// A paired main compact/reload kept the consumer. Not an acknowledgement.
    PrepareKept(Box<Prepare>),
    Poll(WaitId),
    Cancel(WaitId),
    Verdict {
        report: ReportId,
        accepted: bool,
    },
}

#[derive(Clone, PartialEq, Eq)]
pub struct Prepare {
    pub generation: Option<Generation>,
    /// Hook entry time for Stop handoff, not authority to extend any deadline.
    pub started_ms: i64,
    pub process: Option<Process>,
    /// Display only. Never executed.
    pub command: JsString,
    pub skill: Option<JsString>,
    pub event: Event,
}

#[derive(Clone, PartialEq, Eq)]
pub enum Process {
    /// Shim's own pid for a daemon-side lookup. Not proof against pid reuse.
    Pid(u32),
    Identified {
        pid: u32,
        start_time: i64,
        pid_namespace: String,
    },
}

/// Normalized entry and inputs. Tool batches are reduced by the adapter, never a list of calls.
#[derive(Clone, PartialEq, Eq)]
pub enum Event {
    Start {
        source: Option<JsString>,
    },
    SubagentStart {
        source: Option<JsString>,
    },
    Prompt {
        interactive: bool,
    },
    PreInvocation {
        first: bool,
    },
    Before {
        tool: JsString,
        command: Option<JsString>,
        cwd: JsString,
        /// A command that goes on after the call.
        stays: bool,
    },
    PostToolBatch {
        edited: bool,
    },
    PostToolUse,
    Stop {
        active: bool,
        guarded: bool,
    },
    StopSlow {
        guarded: bool,
    },
    SubagentStop {
        active: bool,
        fork: bool,
    },
    Interrupt,
    Wait {
        timeout_ms: u32,
    },
    // Pi
    Run,
    Boundary {
        edited: bool,
        primed: bool,
    },
    Settle,
    // OpenCode
    Register,
    After {
        tool: JsString,
        primer: bool,
    },
    // Both shims
    EndTurn {
        continued: bool,
        /// Claude only: the Stop that a late end belongs to, in milliseconds
        /// since boot. The daemon refuses once a hook has run since (032-510).
        stop: Option<i64>,
    },
    Ping,
}

/// Separate payload type for pre-engine work. Cannot express a poll, vote or fresh claim.
#[derive(Clone, PartialEq, Eq)]
pub enum Lifecycle {
    Open {
        process: Option<Process>,
        origin: Origin,
    },
    EndSession {
        generation: Option<Generation>,
    },
    EndConsumer {
        generation: Option<Generation>,
    },
}

#[derive(Clone, PartialEq, Eq)]
pub enum Origin {
    Start {
        source: Option<JsString>,
    },
    Register,
    /// Register if missing. Never reseed a live consumer at an ordinary boundary.
    InTurn {
        primed: bool,
    },
}

/// The daemon may return this without touching an engine. Opened is not a result.
#[derive(Clone, PartialEq, Eq)]
pub enum LifecycleReply {
    Miss,
    Opened(Generation),
    /// A main compact/reload preserved this generation, regardless of header debt.
    Kept(Generation),
    /// Number of end targets processed, not proof of removal. One target per call.
    Ended(u32),
}

/// Evidence about the answer's generation, never inferred from report or message bytes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PiRegistration {
    /// The held answer contains this generation's header, possibly alongside other news.
    Included,
    /// The daemon observed that the durable owed mark was already clear.
    Cleared,
}

/// A missing answer is not an answer reporting silence. Neither acknowledges a prior report.
#[derive(Clone, PartialEq)]
pub enum Reply {
    Miss,
    Pending {
        wait: WaitId,
        retry_ms: u32,
    },
    Cancelled(WaitId),
    Verdict {
        report: ReportId,
        accepted: bool,
    },
    /// A direct shim Prepare repeated an owed header. The receipt belongs to the new pin.
    Renewed {
        prior: Generation,
        generation: Generation,
        report: ReportId,
        answer: Answer,
    },
    PiAnswer {
        generation: Generation,
        report: Option<ReportId>,
        answer: Answer,
        registration: PiRegistration,
    },
    Answer {
        generation: Option<Generation>,
        report: Option<ReportId>,
        answer: Answer,
    },
}

impl Reply {
    /// Only a matching control acknowledgement confirms this vote or cancellation.
    pub fn matches_control(&self, action: &Action) -> bool {
        match (self, action) {
            (Self::Cancelled(w), Action::Cancel(requested)) => w == requested,
            (
                Self::Verdict { report, accepted },
                Action::Verdict {
                    report: r,
                    accepted: a,
                },
            ) => report == r && accepted == a,
            _ => false,
        }
    }
}

/// Semantic outputs, not shell JSON. Keep the distinctions of PiAnswers and OcAnswers.
#[derive(Clone, PartialEq)]
pub enum Answer {
    Silent,
    Context(JsString),
    Deny(JsString),
    Block(JsString),
    Continue(JsString),
    Wake(JsString),
    Text(Option<JsString>),
    Reason(Option<JsString>),
    Report(Option<JsString>),
    Run {
        primer: Option<JsString>,
        news: Option<JsString>,
    },
    Register {
        registered: bool,
        header: Option<JsString>,
        primer: Option<JsString>,
        stop_wait_ms: Option<f64>,
    },
    Delta {
        text: Option<JsString>,
        stop_wait_ms: Option<f64>,
        /// Outer None is an absent field. Some(None) is an explicit null.
        primer: Option<Option<JsString>>,
    },
    EndTurn {
        ended: bool,
    },
    Pong,
}

pub mod before;
pub mod header;
pub mod news;
pub mod shell;
pub mod stop;
