import { readPolicy } from "../../core/daemon/policy.js";
import { usesSqueal } from "../shared/context.js";
import { deliver } from "../shared/deliver.js";
import { denyCurrentTestCommand, denyOnRegression, testCommandOf } from "../shared/deny.js";
import { withContext, withHarness } from "../shared/hook.js";
import { submitPrompt } from "../shared/prompt.js";
import { endSession, startSession } from "../shared/session.js";
import { stopTurn } from "../shared/stop.js";
import { stopSlow } from "../shared/stop-slow.js";
import type { CodexHandler } from "./hook.js";
import type { CodexHookInput } from "./input.js";
import { keepCodexVersion, registeredSkillLine, skillLine } from "./kept.js";
import { additionalContext, block, deny } from "./output.js";
import { CODEX_TRAITS } from "./traits.js";

/*
 * The Codex hooks of spec 002 D3 on the shared hook code (D5). A consumer is
 * `(session_id, agent_id ?? "main")` from stdin (D2).
 */

/**
 * D2: `clear` acts as `startup` and `resume` (sweep the session's other
 * consumers, register, inject); `fork` mints a thread id and is a new
 * consumer; `compact` keeps the view and says only the primer.
 */
function sessionSource(input: CodexHookInput): { source?: string } {
  const source = input.source === "clear" ? "startup" : input.source;
  return source === undefined ? {} : { source };
}

/**
 * SessionStart: keep this version's copy (spec 005 D3 as amended 2026-10-21)
 * in a repository that uses Squeal, so the daemon it ensures runs from the
 * copy; register, inject the header, the copy's skill line and the primer.
 */
export const sessionStart: CodexHandler = async (input, location, deps) => {
  const resolved = withHarness(deps, CODEX_TRAITS);
  const kept = usesSqueal(location) ? keepCodexVersion(resolved) : resolved;
  const text = await startSession({ ...input, ...sessionSource(input) }, location, kept);
  return text === null
    ? null
    : additionalContext("SessionStart", text, kept.command, skillLine(kept));
};

/**
 * UserPromptSubmit, also for `turn/steer` and queued input: `startTurn`, the
 * undelivered delta on the prompt. Every Codex consumer has no waiter, so the
 * daemon may expire one left idle (001 D10); the prompt then registers it
 * again, and the header restates the current failures. A registration names
 * the kept skill (`registeredSkillLine`, row 005-83).
 */
export const userPromptSubmit: CodexHandler = async (input, location, deps) => {
  const resolved = withHarness(deps, CODEX_TRAITS);
  const text = await submitPrompt(input, location, resolved, { register: true });
  return text === null
    ? null
    : additionalContext(
        "UserPromptSubmit",
        text,
        resolved.command,
        registeredSkillLine(text, resolved),
      );
};

/**
 * PreToolUse, matcher `*`: an idle consumer is put back in a turn; an
 * `apply_patch` (Codex's `tool_name` for `Edit` and `Write` too) after an
 * undelivered regression is denied once, with `interrupt.onRegression` on.
 * `Bash` is never denied by default: the watcher stays the source of truth.
 * With `testCommand.denyWhenCurrent` on, spec 005 D8 denies a test command
 * Squeal has answered once (`denyCurrentTestCommand`), after the regression
 * deny, one reason per call; the policy is read and the command recognized
 * before the store opens.
 */
export const preToolUse: CodexHandler = (input, location, deps) => {
  const resolved = withHarness(deps, CODEX_TRAITS);
  const policy = readPolicy(location.root);
  const testCommand = testCommandOf(location, policy, {
    toolName: input.tool_name ?? "",
    cwd: input.cwd,
    ...(input.command === undefined ? {} : { command: input.command }),
  });
  return withContext(input, location, resolved, async (context) => {
    const reason =
      (await denyOnRegression(context, policy, {
        edit: resolved.harness.editTools.has(input.tool_name ?? ""),
        toolName: input.tool_name ?? "tool",
        command: resolved.command,
      })) ??
      (testCommand === null
        ? null
        : await denyCurrentTestCommand(context, testCommand, (resolved.now ?? Date.now)()));
    return reason === null ? null : deny(reason, resolved.command);
  });
};

/**
 * PostToolUse, matcher `*`, the primary push: once per nested tool call, so
 * the delivery view keeps it idempotent; the second call of a batch finds
 * nothing undelivered. A registration names the kept skill
 * (`registeredSkillLine`, row 005-83).
 */
export const postToolUse: CodexHandler = (input, location, deps) => {
  const resolved = withHarness(deps, CODEX_TRAITS);
  return withContext(input, location, resolved, async (context) => {
    const text = await deliver(context, resolved);
    return text === null
      ? null
      : additionalContext(
          "PostToolUse",
          text,
          resolved.command,
          registeredSkillLine(text, resolved),
        );
  });
};

/**
 * Stop speaks only with news, as a `block` whose reason is the report: Stop
 * has no `additionalContext`, so news always costs a continuation and silence
 * costs nothing. With `stop_hook_active` it never speaks with news again,
 * whatever landed since: `stopTurn` runs `quiet`, which ends the turn and
 * leaves the delta undelivered for the next prompt or tool call, and blocks
 * only for the checks Stop requires while this turn has holds left (spec 019
 * D4 step 3, row 019-14); the turn it ends is handed to the waiting entry.
 */
export const stop: CodexHandler = async (input, location, deps) => {
  const resolved = withHarness(deps, CODEX_TRAITS);
  const active = input.stop_hook_active === true;
  const outcome = await stopTurn(
    { ...input, stopHookActive: active, ...(active ? { quiet: true } : {}) },
    location,
    resolved,
  );
  if (outcome === null) return null;
  return block("block" in outcome ? outcome.block : outcome.news, resolved.command);
};

/**
 * The waiting Stop entry beside `stop` (spec 004 D9 as amended 2026-10-12,
 * 019 D4): waits for the checks Stop requires as `stopSlow` says and blocks
 * with its reason; silent otherwise.
 */
export const stopSlowTier: CodexHandler = async (input, location, deps) => {
  const resolved = withHarness(deps, CODEX_TRAITS);
  const reason = await stopSlow(input, location, resolved);
  return reason === null ? null : block(reason, resolved.command);
};

/**
 * SubagentStart: register `(session_id, agent_id)` and inject the header and
 * the primer, which Codex puts in the subagent's first request (D3 as amended,
 * review wave 1, S2). Without them a subagent's first boundary finds it
 * registered and says only a delta, so it never hears the primer. It keeps
 * the copy it names as a registration does (`registeredSkillLine`, row 005-83).
 */
export const subagentStart: CodexHandler = async (input, location, deps) => {
  if (input.agent_id === undefined) return null;
  const resolved = withHarness(deps, CODEX_TRAITS);
  const text = await startSession(
    { session_id: input.session_id, agent_id: input.agent_id },
    location,
    resolved,
  );
  return text === null
    ? null
    : additionalContext(
        "SubagentStart",
        text,
        resolved.command,
        registeredSkillLine(text, resolved),
      );
};

/**
 * SubagentStop: the subagent path of `stopTurn`, as Claude Code's SubagentStop
 * takes it (spec 004 D7: "a SubagentStop blocks"; row 019-05). It waits up to
 * `stop.waitMs` for pending fast checks, then blocks once while a required
 * check is not current, slow files under `stop.requireSlowSuite` included;
 * Codex 0.164.0 continues the subagent with the reason, as for Stop
 * (`codex-rs/core/src/session/turn.rs`), and its next SubagentStop carries
 * `stop_hook_active`, which never blocks. Without a block `stopTurn`
 * unregisters `(session_id, agent_id)`; the parent's view is untouched. News
 * without a block stays silent: a Codex block always costs a continuation,
 * and the subagent's consumer is already gone.
 */
export const subagentStop: CodexHandler = async (input, location, deps) => {
  if (input.agent_id === undefined) return null;
  const resolved = withHarness(deps, CODEX_TRAITS);
  const outcome = await stopTurn(
    { ...input, stopHookActive: input.stop_hook_active === true },
    location,
    resolved,
  );
  return outcome !== null && "block" in outcome ? block(outcome.block, resolved.command) : null;
};

/**
 * Interrupt: `endTurn`, since no Stop follows an interrupt and no PostToolUse
 * follows the interrupted call. One store write, within its 1 to 3 s clamp.
 */
export const interrupt: CodexHandler = (input, location, deps) =>
  withContext(input, location, withHarness(deps, CODEX_TRAITS), async (context) => {
    await context.delivery.endTurn(context.consumer);
    return null;
  });

/**
 * SessionEnd: unregister the session's consumers, main agent and subagents,
 * in the store of `cwd` only (review wave 1, N3). The Claude Code adapter adds
 * the store of its project directory; Codex gives SessionEnd only the current
 * `cwd`, a Claude Code variable here would be a launcher's (D4), and the rollout
 * at `transcript_path` has no verified format. A consumer left in a repository
 * the thread left by a `turn/start` `cwd` is caught by the next `startup` or
 * `resume` SessionStart of the session there, or by daemon expiry (001 D10).
 */
export const sessionEnd: CodexHandler = async (input, location, deps) => {
  await endSession(input, [location], withHarness(deps, CODEX_TRAITS));
  return null;
};
