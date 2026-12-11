//! The consumer a command's shell runs as (`waitConsumer` in `src/cli/status-wait.ts`).

/// The shell's harness session, and the agent when the shell names one.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ShellSession {
    pub session: Option<String>,
    pub agent: Option<String>,
}

/// The session from `CLAUDE_CODE_SESSION_ID` or `CODEX_SESSION_ID` (set, even empty), else a
/// non-empty `ANTIGRAVITY_CONVERSATION_ID`, else a non-empty `OPENCODE_SESSION_ID` with
/// `OPENCODE_AGENT_ID`, when non-empty, as the agent. `env` reads one variable.
pub fn wait_consumer(env: impl Fn(&str) -> Option<String>) -> ShellSession {
    if let Some(session) = env("CLAUDE_CODE_SESSION_ID").or_else(|| env("CODEX_SESSION_ID")) {
        return ShellSession {
            session: Some(session),
            agent: None,
        };
    }
    let set = |name: &str| env(name).filter(|value| !value.is_empty());
    if let Some(session) = set("ANTIGRAVITY_CONVERSATION_ID") {
        return ShellSession {
            session: Some(session),
            agent: None,
        };
    }
    match set("OPENCODE_SESSION_ID") {
        None => ShellSession::default(),
        Some(session) => ShellSession {
            session: Some(session),
            agent: set("OPENCODE_AGENT_ID"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(vars: &[(&str, &str)]) -> ShellSession {
        wait_consumer(|name| {
            vars.iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| (*v).to_owned())
        })
    }

    #[test]
    fn reads_each_harness_in_typescript_order() {
        let s = |session: &str, agent: Option<&str>| ShellSession {
            session: Some(session.into()),
            agent: agent.map(Into::into),
        };
        assert_eq!(with(&[]), ShellSession::default());
        assert_eq!(
            with(&[("CLAUDE_CODE_SESSION_ID", "c"), ("CODEX_SESSION_ID", "x")]),
            s("c", None)
        );
        // `??`: an empty Claude Code session is still the session.
        assert_eq!(
            with(&[("CLAUDE_CODE_SESSION_ID", ""), ("CODEX_SESSION_ID", "x")]),
            s("", None)
        );
        assert_eq!(with(&[("ANTIGRAVITY_CONVERSATION_ID", "a")]), s("a", None));
        assert_eq!(
            with(&[
                ("ANTIGRAVITY_CONVERSATION_ID", ""),
                ("OPENCODE_SESSION_ID", "o"),
                ("OPENCODE_AGENT_ID", "k")
            ]),
            s("o", Some("k"))
        );
        assert_eq!(
            with(&[("OPENCODE_SESSION_ID", "o"), ("OPENCODE_AGENT_ID", "")]),
            s("o", None)
        );
    }
}
