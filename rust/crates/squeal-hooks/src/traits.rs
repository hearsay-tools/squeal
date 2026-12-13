//! Mirrors src/harness/<adapter>/traits.ts. Traits are local constants, not client assertions.

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Harness {
    ClaudeCode,
    Codex,
    Antigravity,
    Pi,
    OpenCode,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WaitingStop {
    pub recorded: bool,
    pub record_key: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Traits {
    pub waiting_stop: Option<WaitingStop>,
    pub registration_primer: bool,
    pub skill: bool,
    pub edit_tools: &'static [&'static str],
    pub read_only_tools: &'static [&'static str],
    pub shell_tool: &'static str,
    /// False for Pi: edits and test commands only.
    pub before_every_call: bool,
}

impl Harness {
    pub const fn name(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude-code",
            Self::Codex => "codex",
            Self::Antigravity => "antigravity",
            Self::Pi => "pi",
            Self::OpenCode => "opencode",
        }
    }

    pub const fn traits(self) -> Traits {
        use Harness::*;
        let (edit_tools, read_only_tools, shell_tool): (&[&str], &[&str], _) = match self {
            ClaudeCode => (
                &["Edit", "Write", "NotebookEdit"],
                &[
                    "Read",
                    "Grep",
                    "Glob",
                    "LS",
                    "NotebookRead",
                    "WebFetch",
                    "WebSearch",
                    "TodoWrite",
                    "BashOutput",
                    "KillShell",
                    "ExitPlanMode",
                    "AskUserQuestion",
                    "ListMcpResourcesTool",
                    "ReadMcpResourceTool",
                ],
                "Bash",
            ),
            Codex => (&["apply_patch"], &[], "Bash"),
            Antigravity => (
                &[
                    "write_file",
                    "edit_file",
                    "write_to_file",
                    "replace_file_content",
                    "multi_replace_file_content",
                ],
                &[],
                "run_command",
            ),
            Pi => (&["edit", "write"], &["read", "grep", "find", "ls"], "bash"),
            OpenCode => (
                &["edit", "write", "apply_patch"],
                &[
                    "read",
                    "grep",
                    "glob",
                    "list",
                    "webfetch",
                    "websearch",
                    "codesearch",
                    "todoread",
                    "todowrite",
                    "skill",
                    "question",
                ],
                "bash",
            ),
        };
        let waiting_stop = match self {
            Pi | OpenCode => None,
            _ => Some(WaitingStop {
                recorded: !matches!(self, Antigravity),
                record_key: self.name(),
            }),
        };
        Traits {
            waiting_stop,
            registration_primer: waiting_stop.is_some(),
            skill: !matches!(self, OpenCode),
            edit_tools,
            read_only_tools,
            shell_tool,
            before_every_call: !matches!(self, Pi),
        }
    }
}
