import { describe, expect, it } from "vitest";
import { testCommandDenied } from "../../src/core/delivery/test-command-denied.js";
import { omittedTestFilesMetaKey } from "../../src/core/scheduler/omitted-test-files.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import { runHook } from "../../src/harness/claude-code/hooks.js";
import type { HookResult } from "../../src/harness/claude-code/run.js";
import type { AdapterHookDeps } from "../../src/harness/shared/hook.js";
import { check, result, setKey } from "../state/helpers.js";
import { recorded, type SquealRepo, SUBAGENT, squealRepo } from "./helpers.js";

/*
 * Row 005-138 (`docs/specifications/005-agent-adoption/research/told-facts.md`):
 * test-command deny is once per run of a session: ending a session clears the
 * mark, every session start (`resume`, `startup`, `clear`) resets it, and
 * compaction (`compact`) does not. A parent's start never resets an active
 * subagent's own deny mark.
 */

const SILENT: HookResult = { stdout: "", stderr: "", exitCode: 0 };
const deps: AdapterHookDeps = { env: {}, ensureDaemon: async () => "alive" };
const OTHER: TestFileRef = { project: "", path: "test/other.test.ts" };
const ON = { testCommand: { denyWhenCurrent: true } };

const bash = (command: string, overrides: object = {}) => ({
  tool_name: "Bash",
  tool_input: { command },
  ...overrides,
});

const preToolUse = (r: SquealRepo, overrides: object) =>
  runHook("pre-tool-use", recorded("pre-tool-use", r.root, overrides), deps);

/** The deny's reason, or `null` when the call runs. */
async function reasonOf(r: SquealRepo, overrides: object): Promise<string | null> {
  const out = await preToolUse(r, overrides);
  if (out.stdout === "") return null;
  const parsed = JSON.parse(out.stdout) as {
    hookSpecificOutput: { permissionDecision: string; permissionDecisionReason: string };
  };
  expect(parsed.hookSpecificOutput.permissionDecision).toBe("deny");
  return parsed.hookSpecificOutput.permissionDecisionReason;
}

const listed = (r: SquealRepo, count = 0) =>
  r.store.meta.set(omittedTestFilesMetaKey(r.worktreeId), String(count));

/** Registered, `math > adds` passing and current, `OTHER` keyed and passing too; the policy on. */
async function answered(policy: object = ON): Promise<SquealRepo> {
  const r = squealRepo();
  listed(r);
  setKey(r.store, "k9", { file: OTHER, worktreeId: r.worktreeId });
  r.apply(r.pass(), result(check("other > works", OTHER), "pass", { key: "k9" }));
  r.policy(policy);
  await runHook("session-start", recorded("session-start", r.root), deps);
  return r;
}

const OTHER_SESSION = "other-session-1111-2222-3333-444444444444";

describe("test-command deny across session end and restart (row 005-138)", () => {
  it("denies a resumed session's answered test command once more after session-end, with the same reason text", async () => {
    const r = await answered();
    const first = await reasonOf(r, bash("npx vitest run math"));
    expect(first).not.toBeNull();
    expect(testCommandDenied(r.store, r.consumer())).toBe(true);

    await runHook("session-end", recorded("session-end", r.root), deps);
    expect(testCommandDenied(r.store, r.consumer())).toBe(false);
    await runHook("session-start", recorded("session-start", r.root, { source: "resume" }), deps);

    const second = await reasonOf(r, bash("npx vitest run math"));
    expect(second).toBe(first);
    expect(testCommandDenied(r.store, r.consumer())).toBe(true);
    expect(await preToolUse(r, bash("npx vitest run math"))).toEqual(SILENT);
  });

  it("denies a resumed session once more also when another session of the worktree was denied while it was ended", async () => {
    const r = await answered();
    const first = await reasonOf(r, bash("npx vitest run math"));
    expect(first).not.toBeNull();

    await runHook("session-end", recorded("session-end", r.root), deps);

    await runHook(
      "session-start",
      recorded("session-start", r.root, { session_id: OTHER_SESSION }),
      deps,
    );
    expect(
      await reasonOf(r, bash("npx vitest run math", { session_id: OTHER_SESSION })),
    ).not.toBeNull();

    await runHook("session-start", recorded("session-start", r.root, { source: "resume" }), deps);
    expect(await reasonOf(r, bash("npx vitest run math"))).toBe(first);
    expect(await preToolUse(r, bash("npx vitest run math"))).toEqual(SILENT);
  });

  it.each(["resume", "startup", "clear"] as const)(
    "denies a still-registered session's answered test command once more after session-start (%s)",
    async (source) => {
      const r = await answered();
      const first = await reasonOf(r, bash("npx vitest run math"));
      expect(first).not.toBeNull();

      await runHook("session-start", recorded("session-start", r.root, { source }), deps);
      expect(testCommandDenied(r.store, r.consumer())).toBe(false);

      expect(await reasonOf(r, bash("npx vitest run math"))).toBe(first);
      expect(testCommandDenied(r.store, r.consumer())).toBe(true);
      expect(await preToolUse(r, bash("npx vitest run math"))).toEqual(SILENT);
    },
  );

  it("runs a session's answered test command without denying again after compaction", async () => {
    const r = await answered();
    expect(await reasonOf(r, bash("npx vitest run math"))).not.toBeNull();

    await runHook("session-start", recorded("session-start", r.root, { source: "compact" }), deps);

    expect(await preToolUse(r, bash("npx vitest run math"))).toEqual(SILENT);
    expect(testCommandDenied(r.store, r.consumer())).toBe(true);
  });

  it("does not reset a subagent's own deny when its parent restarts without registering the subagent again", async () => {
    // `clear` registers the parent with `atStart: true` without sweeping its subagent (`session.ts`).
    const r = await answered();
    await runHook("session-start", recorded("subagent-start", r.root), deps);
    const sub = { agent_id: SUBAGENT };
    const subConsumer = r.consumer(SUBAGENT);
    expect(await reasonOf(r, bash("npx vitest run math", sub))).not.toBeNull();
    expect(testCommandDenied(r.store, subConsumer)).toBe(true);

    await runHook("session-start", recorded("session-start", r.root, { source: "clear" }), deps);

    expect(testCommandDenied(r.store, subConsumer)).toBe(true);
    expect(await preToolUse(r, bash("npx vitest run math", sub))).toEqual(SILENT);

    // `resume` sweeps the earlier run's subagent (`unregisterSession`), so an un-re-registered
    // subagent is no longer registered and is not denied again either.
    await runHook("session-start", recorded("session-start", r.root, { source: "resume" }), deps);
    expect(await preToolUse(r, bash("npx vitest run math", sub))).toEqual(SILENT);
  });
});
