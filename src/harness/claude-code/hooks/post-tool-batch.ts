import { deliver, mayEdit } from "../../shared/deliver.js";
import { withContext, withHarness } from "../../shared/hook.js";
import { isFork } from "../fork.js";
import { additionalContext, type Handler } from "../hook.js";
import { CLAUDE_CODE_TRAITS } from "../traits.js";

/**
 * PostToolBatch (D9), the primary push channel: the consumer's delta, or
 * nothing, as `deliver` says, which names an edit in the batch while no
 * daemon validates (task 001-112). One of Claude Code's internal forks is not
 * a consumer, so it is never registered here (review wave 6, N4).
 */
export const postToolBatch: Handler = async (input, location, deps) => {
  if (isFork(input)) return null;
  const resolved = withHarness(deps, CLAUDE_CODE_TRAITS);
  return withContext(input, location, resolved, async (context) => {
    const text = await deliver(
      context,
      resolved,
      mayEdit(resolved.harness.readOnlyTools, input.tool_names),
    );
    return text === null ? null : additionalContext(input, text);
  });
};
