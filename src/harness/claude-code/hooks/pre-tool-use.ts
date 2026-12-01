import { beforeTool } from "../../shared/before-tool.js";
import { isFork } from "../fork.js";
import type { Handler } from "../hook.js";

/**
 * PreToolUse on every tool (D9, task 001-93), via `beforeTool`
 * (`denyOnRegression`, then spec 005 D8's opt-in deny of a `Bash` test command
 * Squeal has answered, one reason per call). One of Claude Code's internal
 * forks is not a consumer, so it is never denied and never starts a turn
 * (review wave 6, N4).
 */
export const preToolUse: Handler = async (input, location, deps) => {
  if (isFork(input)) return null;
  const reason = await beforeTool(input, location, deps, {
    toolName: input.tool_name ?? "",
    cwd: input.cwd,
    ...(input.command === undefined ? {} : { command: input.command }),
  });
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
};
