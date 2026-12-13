use super::{Event, Harness, Input, Options, input::Parsed};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Entry {
    Start,
    ChildStart,
    End,
    Prompt,
    Before,
    Stop,
    Slow,
    ChildStop,
    Wait,
    Batch,
    Post,
    Interrupt,
    Invocation,
}

impl Entry {
    pub fn select(harness: Harness, name: &str) -> Option<Self> {
        use Harness::*;
        Some(match (harness, name) {
            (ClaudeCode | Codex | Antigravity, "session-start") => Self::Start,
            (ClaudeCode | Codex | Antigravity, "pre-tool-use") => Self::Before,
            (ClaudeCode | Codex | Antigravity, "stop") => Self::Stop,
            (ClaudeCode | Codex | Antigravity, "stop-slow") => Self::Slow,
            (ClaudeCode | Codex, "session-end") => Self::End,
            (ClaudeCode | Codex, "user-prompt-submit") => Self::Prompt,
            (ClaudeCode, "waiter") => Self::Wait,
            (ClaudeCode, "post-tool-batch") => Self::Batch,
            (Codex, "subagent-start") => Self::ChildStart,
            (Codex, "subagent-stop") => Self::ChildStop,
            (Codex, "interrupt") => Self::Interrupt,
            (Codex, "post-tool-use") => Self::Post,
            (Antigravity, "pre-invocation") => Self::Invocation,
            _ => return None,
        })
    }

    /// Run after root selection. In particular Codex clear is a restart of the
    /// consumer, not a request to relocate the session.
    pub fn normalize(self, h: Harness, p: &mut Parsed, options: &Options) -> Option<Event> {
        let i = &mut p.input;
        let child = i.agent.is_some();
        let fork = h == Harness::ClaudeCode
            && child
            && i.agent_type.as_ref().is_some_and(|s| s.is_empty());
        if fork && matches!(self, Self::Start | Self::Before | Self::Batch | Self::Slow) {
            return None;
        }
        Some(match self {
            Self::Start | Self::ChildStart => {
                if self == Self::ChildStart {
                    *i = Input {
                        session: i.session.clone(),
                        agent: Some(i.agent.clone()?),
                        ..Input::default()
                    };
                } else if h == Harness::Antigravity
                    || (h == Harness::Codex && i.source.as_ref().is_some_and(|s| s == "clear"))
                {
                    i.source = Some("startup".into());
                }
                let source = i.source.clone();
                if child {
                    Event::SubagentStart { source }
                } else {
                    Event::Start { source }
                }
            }
            Self::Prompt => Event::Prompt {
                interactive: h == Harness::Codex || options.interactive,
            },
            Self::Invocation => Event::PreInvocation { first: p.first },
            Self::Before => Event::Before {
                tool: std::mem::take(&mut p.tool),
                command: p.command.take(),
                cwd: p.tool_cwd.take().unwrap_or_else(|| p.cwd.clone()),
            },
            Self::Batch => {
                let read_only = h.traits().read_only_tools;
                let edited = i.tools.as_ref().is_none_or(|names| {
                    names
                        .iter()
                        .any(|name| !read_only.iter().any(|t| name == *t))
                });
                Event::PostToolBatch { edited }
            }
            Self::Post => Event::PostToolUse,
            Self::Interrupt => Event::Interrupt,
            Self::ChildStop if !child => return None,
            Self::Stop | Self::ChildStop if child => Event::SubagentStop {
                active: p.active,
                fork,
            },
            Self::Stop => Event::Stop {
                active: p.active,
                guarded: p.guarded,
            },
            Self::Slow if !p.guarded && !child => Event::StopSlow { guarded: false },
            Self::Wait if !child && options.interactive => Event::Wait {
                timeout_ms: options.waiter_ms,
            },
            _ => return None,
        })
    }
}
