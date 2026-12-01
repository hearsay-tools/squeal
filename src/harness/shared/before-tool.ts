import { readPolicy } from "../../core/daemon/policy.js";
import type { ConsumerInput, HookLocation } from "./context.js";
import { denyCurrentTestCommand, denyOnRegression, testCommandOf } from "./deny.js";
import { type HookDeps, withContext } from "./hook.js";

/**
 * The shared before-tool step across harnesses (`harness-traits.md`):
 * (1) reads the policy before opening the store;
 * (2) recognizes a test command on `deps.harness.shellTool` (under the shared
 *     recognizer's `"Bash"` shell tool name);
 * (3) under `edits-and-test-commands`, returns `null` without opening the store
 *     unless the call edits or is a recognized test command;
 * (4) opens the store (`withContext`);
 * (5) runs `denyOnRegression` (every call under `every-call`; only an edit
 *     under `edits-and-test-commands`);
 * (6) when (5) allowed the call and (2) found a test command, reads the clock
 *     and runs `denyCurrentTestCommand`.
 *
 * Returns the denial reason, or `null` to let the call run.
 */
export async function beforeTool(
  input: ConsumerInput,
  location: HookLocation,
  deps: HookDeps,
  call: { readonly toolName: string; readonly command?: string; readonly cwd: string },
): Promise<string | null> {
  const { harness } = deps;
  const policy = readPolicy(location.root);
  const testCommand =
    call.toolName === harness.shellTool
      ? testCommandOf(location, policy, {
          toolName: "Bash",
          cwd: call.cwd,
          ...(call.command === undefined ? {} : { command: call.command }),
        })
      : null;
  const edit = harness.editTools.has(call.toolName);
  if (harness.beforeTool === "edits-and-test-commands" && !edit && testCommand === null) {
    return null;
  }
  return withContext(input, location, deps, async (context) => {
    const denied =
      harness.beforeTool === "every-call" || edit
        ? await denyOnRegression(context, policy, {
            edit,
            toolName: call.toolName === "" ? "tool" : call.toolName,
            command: deps.command,
          })
        : null;
    if (denied !== null || testCommand === null) return denied;
    return denyCurrentTestCommand(context, testCommand, (deps.now ?? Date.now)());
  });
}
