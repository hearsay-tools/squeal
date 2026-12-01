import { withHarness } from "../../shared/hook.js";
import { stopSlow as waitForSlowTier } from "../../shared/stop-slow.js";
import { isFork } from "../fork.js";
import type { Handler } from "../hook.js";
import { CLAUDE_CODE_TRAITS } from "../traits.js";

/**
 * The waiting Stop entry beside `stop` (spec 004 D9 as amended 2026-10-12,
 * 019 D4): a main agent's Stop waits for the checks Stop requires as the
 * shared `stopSlow` says, and a block is Claude Code's `decision: "block"`.
 * Not registered for SubagentStop; a fork says nothing.
 */
export const stopSlow: Handler = async (input, location, deps) => {
  if (isFork(input)) return null;
  const reason = await waitForSlowTier(input, location, withHarness(deps, CLAUDE_CODE_TRAITS));
  return reason === null ? null : { output: { decision: "block", reason } };
};
