use super::*;
use Harness::*;

pub(super) fn source(h: Harness, v: &Value) -> Result<Option<JsString>> {
    match (h, v.as_str()) {
        (OpenCode, _) => Err(Invalid),
        (Pi, Some("startup" | "resume" | "reload" | "fork" | "new"))
        | (Antigravity, Some("startup"))
        | (ClaudeCode | Codex, _) => optional(v, |s| text(s, 256)),
        _ => Err(Invalid),
    }
}

impl Event {
    pub(super) fn read(h: Harness, main: bool, v: &Value) -> Result<Self> {
        use Event::*;
        Ok(match (h, tagged(v)?) {
            (_, ("start", [s])) if main => Start {
                source: source(h, s)?,
            },
            (ClaudeCode | Codex, ("subagentStart", [s])) if !main => SubagentStart {
                source: source(h, s)?,
            },
            (ClaudeCode | Codex | OpenCode, ("prompt", [interactive])) => Prompt {
                interactive: flag(interactive)?,
            },
            (Antigravity, ("preInvocation", [first])) => PreInvocation {
                first: flag(first)?,
            },
            (_, ("before", [name, c, dir, rest @ ..]))
                if matches!(rest, [] | [Value::Bool(true)]) =>
            {
                let tool = text(name, 1024)?;
                let traits = h.traits();
                let shell = tool == traits.shell_tool;
                if (!shell && !c.is_null())
                    || (!shell && !rest.is_empty())
                    || (h == Pi && !shell && !traits.edit_tools.iter().any(|name| tool == *name))
                {
                    return Err(Invalid);
                }
                Before {
                    tool,
                    command: optional(c, |s| text(s, 128 * 1024))?,
                    cwd: nonempty(dir, 4096)?,
                    stays: !rest.is_empty(),
                }
            }
            (ClaudeCode, ("postToolBatch", [edited])) => PostToolBatch {
                edited: flag(edited)?,
            },
            (Codex, ("postToolUse", [])) => PostToolUse,
            (ClaudeCode | Codex | Antigravity | OpenCode, ("stop", [active, guarded])) if main => {
                let active = flag(active)?;
                let guarded = flag(guarded)?;
                if (guarded && h != Antigravity) || (active && h == OpenCode) {
                    return Err(Invalid);
                }
                Stop { active, guarded }
            }
            (ClaudeCode | Codex | Antigravity, ("stopSlow", [guarded])) if main => {
                let guarded = flag(guarded)?;
                if guarded && h != Antigravity {
                    return Err(Invalid);
                }
                StopSlow { guarded }
            }
            (ClaudeCode | Codex, ("subagentStop", [active, fork])) if !main => {
                let fork = flag(fork)?;
                if fork && h != ClaudeCode {
                    return Err(Invalid);
                }
                SubagentStop {
                    active: flag(active)?,
                    fork,
                }
            }
            (Codex, ("interrupt", [])) => Interrupt,
            (ClaudeCode | Pi | OpenCode, ("wait", [timeout])) if main => Wait {
                timeout_ms: bounded(timeout, MAX_WAIT_MS)?,
            },
            (Pi, ("run", [])) => Run,
            (Pi, ("boundary", [edited, primed])) => Boundary {
                edited: flag(edited)?,
                primed: flag(primed)?,
            },
            (Pi, ("settle", [])) => Settle,
            (OpenCode, ("register", [])) => Register,
            (OpenCode, ("after", [tool, primer])) => After {
                tool: text(tool, 1024)?,
                primer: flag(primer)?,
            },
            (Pi | OpenCode, ("endTurn", [c])) if main => {
                let continued = flag(c)?;
                if continued && h == Pi {
                    return Err(Invalid);
                }
                EndTurn {
                    continued,
                    stop: None,
                }
            }
            (ClaudeCode, ("endTurn", [stop])) if main => EndTurn {
                continued: false,
                stop: Some(stop.as_i64().ok_or(Invalid)?),
            },
            (Pi | OpenCode, ("ping", [])) => Ping,
            _ => return Err(Invalid),
        })
    }

    pub(super) fn value(&self) -> Value {
        use Event::*;
        match self {
            Start { source } => array!["start", source.as_ref()],
            SubagentStart { source } => array!["subagentStart", source.as_ref()],
            Prompt { interactive } => array!["prompt", *interactive],
            PreInvocation { first } => array!["preInvocation", *first],
            Before {
                tool,
                command,
                cwd,
                stays,
            } => {
                let command = command.as_ref();
                if *stays {
                    array!["before", tool, command, cwd, true]
                } else {
                    array!["before", tool, command, cwd]
                }
            }
            PostToolBatch { edited } => array!["postToolBatch", *edited],
            PostToolUse => array!["postToolUse"],
            Stop { active, guarded } => array!["stop", *active, *guarded],
            StopSlow { guarded } => array!["stopSlow", *guarded],
            SubagentStop { active, fork } => array!["subagentStop", *active, *fork],
            Interrupt => array!["interrupt"],
            Wait { timeout_ms } => array!["wait", i64::from(*timeout_ms)],
            Run => array!["run"],
            Boundary { edited, primed } => array!["boundary", *edited, *primed],
            Settle => array!["settle"],
            Register => array!["register"],
            After { tool, primer } => array!["after", tool, *primer],
            EndTurn { stop: Some(at), .. } => array!["endTurn", *at],
            EndTurn { continued, .. } => array!["endTurn", *continued],
            Ping => array!["ping"],
        }
    }
}
