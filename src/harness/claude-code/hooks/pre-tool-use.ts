import { readPolicy } from "../../../core/daemon/policy.js";
import { denyCurrentTestCommand, denyOnRegression, testCommandOf } from "../../shared/deny.js";
import { withContext, withHarness } from "../../shared/hook.js";
import { isFork } from "../fork.js";
import type { Handler } from "../hook.js";
import { CLAUDE_CODE_TRAITS } from "../traits.js";

/**
 * PreToolUse on every tool (D9, task 001-93), as `denyOnRegression` says, then
 * spec 005 D8's opt-in deny of a `Bash` test command Squeal has answered
 * (`denyCurrentTestCommand`), one reason per call. The policy is read and the
 * command recognized before the store opens. One of Claude Code's internal
 * forks is not a consumer, so it is never denied and never starts a turn
 * (review wave 6, N4).
 */
export const preToolUse: Handler = async (input, location, deps) => {
  if (isFork(input)) return null;
  const resolved = withHarness(deps, CLAUDE_CODE_TRAITS);
  const policy = readPolicy(location.root);
  const toolName = input.tool_name ?? "";
  const testCommand = testCommandOf(location, policy, {
    toolName,
    cwd: input.cwd,
    ...(input.command === undefined ? {} : { command: input.command }),
  });
  return withContext(input, location, resolved, async (context) => {
    const reason =
      (await denyOnRegression(context, policy, {
        edit: resolved.harness.editTools.has(toolName),
        toolName: input.tool_name ?? "tool",
      })) ??
      (testCommand === null
        ? null
        : await denyCurrentTestCommand(context, testCommand, (resolved.now ?? Date.now)()));
    if (reason === null) return null;
    return {
      output: {
        hookSpecificOutput: {
          hookEventName: "PreToolUse",
          permissionDecision: "deny",
          permissionDecisionReason: reason,
        },
      },
    };
  });
};
