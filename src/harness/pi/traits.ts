import { declareHarnessTraits, type HarnessTraits } from "../shared/traits.js";

/** Pi's file writers (research, events 3): what `interrupt.onRegression` blocks. */
export const PI_EDIT_TOOLS: ReadonlySet<string> = new Set(["edit", "write"]);

/** Pi's tools that change no file (research, events 3): a batch of only these edited nothing. */
export const PI_READ_ONLY_TOOLS: ReadonlySet<string> = new Set(["read", "grep", "find", "ls"]);

/** Pi's hook traits (spec 009 D3, row 005-117). */
export const PI_TRAITS: HarnessTraits = declareHarnessTraits({
  waitingStop: null,
  registrationPrimer: false,
  skill: true,
  editTools: PI_EDIT_TOOLS,
  readOnlyTools: PI_READ_ONLY_TOOLS,
  shellTool: "bash",
  beforeTool: "edits-and-test-commands",
});
