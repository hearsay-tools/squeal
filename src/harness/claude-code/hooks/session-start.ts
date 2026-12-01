import { withHarness } from "../../shared/hook.js";
import { startSession } from "../../shared/session.js";
import { isFork } from "../fork.js";
import { additionalContext, type Handler } from "../hook.js";
import { CLAUDE_CODE_TRAITS } from "../traits.js";

/**
 * SessionStart and SubagentStart (D9): inject what `startSession` returns.
 *
 * Lessons, defect 9: the SubagentStart of one of Claude Code's internal forks
 * does nothing, since a fork is not a consumer.
 */
export const sessionStart: Handler = async (input, location, deps) => {
  if (isFork(input)) return null;
  const text = await startSession(input, location, withHarness(deps, CLAUDE_CODE_TRAITS));
  return text === null ? null : additionalContext(input, text);
};
