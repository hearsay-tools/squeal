import { declareHarnessTraits, type HarnessTraits } from "../shared/traits.js";

/** Codex's hook traits (spec 002 D3, 019 D4). */
export const CODEX_TRAITS: HarnessTraits = declareHarnessTraits({
  waitingStop: { recorded: true, recordKey: "codex" },
  registrationPrimer: true,
  skill: true,
  editTools: new Set(["apply_patch"]),
  readOnlyTools: new Set(),
  shellTool: "Bash",
  beforeTool: "every-call",
});
