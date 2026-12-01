import { declareHarnessTraits, type HarnessTraits } from "../shared/traits.js";

/** The file writers of the CLI and of the App and IDE (spec 024 D3): what `interrupt.onRegression` denies. */
export const EDIT_TOOLS: ReadonlySet<string> = new Set([
  "write_file",
  "edit_file",
  "write_to_file",
  "replace_file_content",
  "multi_replace_file_content",
]);

/** Antigravity's hook traits (spec 024 D3). */
export const ANTIGRAVITY_TRAITS: HarnessTraits = declareHarnessTraits({
  waitingStop: { recorded: false, recordKey: "antigravity" },
  registrationPrimer: true,
  skill: true,
  editTools: EDIT_TOOLS,
  readOnlyTools: new Set(),
  shellTool: "run_command",
  beforeTool: "every-call",
});
