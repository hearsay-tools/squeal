import { declareHarnessTraits, type HarnessTraits } from "../shared/traits.js";

/** OpenCode's file writers (research, plugins 4): what `interrupt.onRegression` blocks. */
export const OPENCODE_EDIT_TOOLS: ReadonlySet<string> = new Set(["edit", "write", "apply_patch"]);

/**
 * OpenCode 1.18.35's built-in tools that change no file. Any other tool may:
 * the writers, `bash`, `task` (a child's edits) and a plugin's or MCP
 * server's tool.
 */
export const OPENCODE_READ_ONLY_TOOLS: ReadonlySet<string> = new Set([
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
]);

/** OpenCode's hook traits (spec 008 D3, row 005-117, row 005-126). */
export const OPENCODE_TRAITS: HarnessTraits = declareHarnessTraits({
  waitingStop: null,
  registrationPrimer: false,
  skill: false,
  editTools: OPENCODE_EDIT_TOOLS,
  readOnlyTools: OPENCODE_READ_ONLY_TOOLS,
  shellTool: "bash",
  beforeTool: "every-call",
});
