//! Runtime inputs. Keep missing, false and empty distinct. No raw stdin crosses the port.
use super::{Harness, JsString};
use squeal_json::{Value, parse};
use squeal_text::js;

/// The fields passed to shared decisions. Antigravity passes only session (and source
/// at start); Codex SubagentStart passes only session and agent.
#[derive(Default)]
pub struct Input {
    pub session: JsString,
    pub agent: Option<JsString>,
    pub cwd: Option<JsString>,
    pub event_name: Option<JsString>,
    pub agent_type: Option<JsString>,
    pub turn: Option<JsString>,
    pub tool: Option<JsString>,
    pub command: Option<JsString>,
    pub tools: Option<Vec<JsString>>,
    pub active: Option<bool>,
    pub source: Option<JsString>,
    pub transcript: Option<JsString>,
}

impl Input {
    /// Reject unrepresentable identities before mutating retained roots. The
    /// exchange reserves `main` for an absent agent, NUL separates root keys,
    /// and LF separates consumer slots.
    pub(super) fn routable(&self) -> bool {
        let valid =
            |id: &JsString| id.len_utf16() <= 1024 && !id.units().any(|u| matches!(u, 0 | 10));
        valid(&self.session) && self.agent.as_ref().is_none_or(|a| a != "main" && valid(a))
    }

    pub(super) fn root_key(&self) -> JsString {
        match &self.agent {
            Some(agent) => js![self.session, "\0", agent],
            None => self.session.clone(),
        }
    }
}

pub(super) struct Parsed {
    pub input: Input,
    pub cwd: JsString,
    pub tool: JsString,
    pub command: Option<JsString>,
    pub tool_cwd: Option<JsString>,
    pub first: bool,
    pub active: bool,
    pub guarded: bool,
}

fn nonempty(v: &Value) -> Option<JsString> {
    v.as_js_str().filter(|s| !s.is_empty()).cloned()
}

pub(super) fn read(h: Harness, stdin: &str) -> Option<Parsed> {
    let v = parse(stdin).ok()?;
    if h == Harness::Antigravity {
        return antigravity(&v);
    }
    let codex = h == Harness::Codex;
    let session = nonempty(&v["session_id"])?;
    let cwd = nonempty(&v["cwd"])?;
    let agent = nonempty(&v["agent_id"]);
    let transcript = if codex {
        // Codex schema field used to exclude unnamed review threads, not a file to read.
        nonempty(&v[stringify!(transcript_path)])
    } else {
        None
    };
    if agent.is_none()
        && let Some(path) = &transcript
    {
        let suffix = js![session, ".jsonl"];
        if !path
            .units()
            .collect::<Vec<_>>()
            .ends_with(&suffix.units().collect::<Vec<_>>())
        {
            return None;
        }
    }
    let tool = v["tool_name"].as_js_str().cloned();
    let command = if v["tool_name"] == "Bash" {
        v["tool_input"]["command"].as_js_str().cloned()
    } else {
        None
    };
    let tools = if codex {
        None
    } else {
        v["tool_calls"].as_array().and_then(|calls| {
            calls
                .iter()
                .map(|c| c["tool_name"].as_js_str().cloned())
                .collect()
        })
    };
    let active = v["stop_hook_active"].as_bool();
    Some(Parsed {
        input: Input {
            session,
            agent,
            cwd: Some(cwd.clone()),
            event_name: Some(v["hook_event_name"].as_js_str()?.clone()),
            agent_type: v["agent_type"].as_js_str().cloned(),
            turn: if codex {
                v["turn_id"].as_js_str().cloned()
            } else {
                None
            },
            tool: tool.clone(),
            command: command.clone(),
            tools,
            active,
            source: v["source"].as_js_str().cloned(),
            transcript,
        },
        cwd,
        tool: tool.unwrap_or_default(),
        command,
        tool_cwd: None,
        first: false,
        active: active == Some(true),
        guarded: false,
    })
}

fn antigravity(v: &Value) -> Option<Parsed> {
    v["hookEventName"].as_js_str()?;
    let session = nonempty(&v["conversationId"])?;
    let cwd = nonempty(&v["cwd"])
        .or_else(|| v["workspacePaths"].as_array()?.iter().find_map(nonempty))?;
    let tool = nonempty(&v["toolCall"]["name"]).unwrap_or_default();
    let args = &v["toolCall"]["args"];
    let (command, tool_cwd) = if tool == "run_command" {
        (
            args["CommandLine"].as_js_str().cloned(),
            nonempty(&args["Cwd"]),
        )
    } else {
        (None, None)
    };
    let first = match v["invocationNum"] {
        Value::Int(n) => n == 0,
        Value::Real(n) => n == 0.0,
        _ => true,
    };
    let active = v["continuationActive"].as_bool() == Some(true)
        || match v["executionNum"] {
            Value::Int(n) => n > 0,
            Value::Real(n) => n > 0.0,
            _ => false,
        };
    let guarded = v["fullyIdle"].as_bool() == Some(false)
        || nonempty(&v["terminationReason"]).is_some_and(|s| s != "NO_TOOL_CALL");
    Some(Parsed {
        input: Input {
            session,
            ..Input::default()
        },
        cwd,
        tool,
        command,
        tool_cwd,
        first,
        active,
        guarded,
    })
}
