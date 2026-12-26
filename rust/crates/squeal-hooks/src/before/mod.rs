//! Pre-tool decisions over trusted, borrowed facts. See NOTES.md for the two write boundaries.
mod command;
mod evidence;
mod files;
mod reason;
mod shell;

pub use command::{Command, Context, Jest, NodeProject, Project, Python, recognize};
pub use files::{Listing, Matching, Ordinary, resolve};

use crate::{Event, Harness};
pub use evidence::{FileEvidence, Inherited, Live, Observed, Outcome, State};
use squeal_json::JsString;

#[derive(Clone, Copy)]
pub struct Policy {
    pub on_regression: bool,
    pub deny_when_current: bool,
}

/// The exact tool cwd spelling that yielded `context.cwd`. Never the daemon's cwd.
#[derive(Clone, Copy)]
pub struct Resolved<'a> {
    pub input: &'a JsString,
    pub context: &'a Context<'a>,
}

/// What needs reading. No consumer lookup at all for `Skip`.
pub enum Plan<'a> {
    Skip,
    Resume,
    PeekPassToFail {
        tool: &'a str,
    },
    Test {
        resume: bool,
        request: TestRequest<'a>,
    },
}

pub struct TestRequest<'a> {
    text: &'a str,
    source: Resolved<'a>,
    command: Command,
}

impl TestRequest<'_> {
    /// Original command, for gathering matcher facts before the final short snapshot.
    pub fn command(&self) -> &Command {
        &self.command
    }
}

/// Recognize before opening a snapshot. Ignore commands on non-shell tools.
pub fn plan<'a>(
    harness: Harness,
    event: &'a Event,
    policy: Policy,
    source: Option<Resolved<'a>>,
) -> Plan<'a> {
    let Event::Before {
        tool, command, cwd, ..
    } = event
    else {
        return Plan::Skip;
    };
    let traits = harness.traits();
    let name = tool.as_str().unwrap_or("");
    let edit = traits.edit_tools.contains(&name);
    if edit && policy.on_regression {
        return Plan::PeekPassToFail { tool: name };
    }
    let resume = traits.before_every_call || edit;
    if policy.deny_when_current
        && name == traits.shell_tool
        && let Some(text) = command.as_ref().and_then(JsString::as_str)
        && let Some(source) = source.filter(|s| s.input == cwd)
        && let Some(command) = recognize(text, source.context)
    {
        return Plan::Test {
            resume,
            request: TestRequest {
                text,
                source,
                command,
            },
        };
    }
    if resume { Plan::Resume } else { Plan::Skip }
}

/// Presence of *any* stored testCommandDenied slot, including unreadable, means spent.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Consumer {
    Unregistered,
    Available,
    Spent,
}

/// Row 88's restricted, verified delivery only. No delta is not a missing projection.
pub enum Peek<'a> {
    Unavailable,
    Silent,
    PassToFail(&'a JsString),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Immediate {
    None,
    Resume,
    SilentPeek,
}

/// `Spend` requires a successful conditional write before output. `HoldPeek` requires a
/// receipt for *all* its effects, including heard/turn. Neither is permission to rerun a write.
pub enum Decision {
    Allow(Immediate),
    HoldPeek {
        reason: JsString,
    },
    Spend {
        resume: bool,
        revision: i64,
        selected: Vec<usize>,
        reason: JsString,
    },
}

impl Plan<'_> {
    pub fn decide(&self, consumer: Consumer, peek: Peek<'_>, live: Option<&Live<'_>>) -> Decision {
        if consumer == Consumer::Unregistered {
            return Decision::Allow(Immediate::None);
        }
        match self {
            Self::Skip => Decision::Allow(Immediate::None),
            Self::Resume => Decision::Allow(Immediate::Resume),
            Self::PeekPassToFail { tool } => match peek {
                Peek::PassToFail(delta) if !delta.is_empty() => Decision::HoldPeek {
                    reason: reason::edit(tool, delta),
                },
                Peek::Silent => Decision::Allow(Immediate::SilentPeek),
                _ => Decision::Allow(Immediate::Resume),
            },
            Self::Test { resume, request } => {
                if consumer == Consumer::Available
                    && let Some(live) = live
                    && let Some(selected) = live.answered(request)
                {
                    return Decision::Spend {
                        resume: *resume,
                        revision: live.revision,
                        reason: reason::test(live, &selected),
                        selected,
                    };
                }
                Decision::Allow(if *resume {
                    Immediate::Resume
                } else {
                    Immediate::None
                })
            }
        }
    }
}
