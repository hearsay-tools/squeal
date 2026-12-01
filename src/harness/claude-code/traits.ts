import { declareHarnessTraits, type HarnessTraits } from "../shared/traits.js";

/** The tools whose call a regression denies once: the old matcher, `Edit|Write|NotebookEdit`. */
export const CLAUDE_CODE_EDIT_TOOLS: ReadonlySet<string> = new Set([
  "Edit",
  "Write",
  "NotebookEdit",
]);

/**
 * Claude Code's tools known not to change files in the worktree. Any other
 * named tool may: an edit tool, a shell, a subagent, or a custom tool such as
 * an MCP server's write (review wave 11f, S2).
 */
export const CLAUDE_CODE_READ_ONLY_TOOLS: ReadonlySet<string> = new Set([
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
]);

/** Claude Code's hook traits (spec 001 D9, 019 D4). */
export const CLAUDE_CODE_TRAITS: HarnessTraits = declareHarnessTraits({
  waitingStop: { recorded: true, recordKey: "claude-code" },
  registrationPrimer: true,
  skill: true,
  editTools: CLAUDE_CODE_EDIT_TOOLS,
  readOnlyTools: CLAUDE_CODE_READ_ONLY_TOOLS,
  shellTool: "Bash",
  beforeTool: "every-call",
});
