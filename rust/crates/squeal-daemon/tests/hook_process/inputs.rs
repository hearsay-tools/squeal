//! Synthetic Claude and Codex inputs with the session first. Some fixtures
//! deliberately use a different field order and build the event at the call.
use squeal_json::{Value, object};

pub(super) fn event(session: &str, name: &str, cwd: &str) -> Value {
    object! {
        "session_id" => session,
        "hook_event_name" => name,
        "cwd" => cwd
    }
}

pub(super) fn session_start(session: &str, cwd: &str, source: &str) -> Value {
    object! {
        "session_id" => session,
        "hook_event_name" => "SessionStart",
        "cwd" => cwd,
        "source" => source
    }
}

pub(super) fn bash(session: &str, cwd: &str, command: &str) -> Value {
    object! {
        "session_id" => session,
        "hook_event_name" => "PreToolUse",
        "cwd" => cwd,
        "tool_name" => "Bash",
        "tool_input" => object! {"command" => command}
    }
}
