import { describe, expect, it } from "vitest";
import { testCommandDenied } from "../../src/core/delivery/test-command-denied.js";
import { omittedTestFilesMetaKey } from "../../src/core/scheduler/omitted-test-files.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import { runHook } from "../../src/harness/claude-code/hooks.js";
import type { HookResult } from "../../src/harness/claude-code/run.js";
import type { AdapterHookDeps } from "../../src/harness/shared/hook.js";
import { check, result, setKey } from "../state/helpers.js";
import { recorded, type SquealRepo, squealRepo } from "./helpers.js";

/*
 * Row 005-133: today's test-command deny behaviour across session end,
 * resume, second start, and compaction. Rows 005-135 and 005-136 will
 * change cases (a) and (c).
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

describe("test-command deny across session end and restart today (row 005-133)", () => {
  it("runs a resumed session's answered test command without denying again after session-end", async () => {
    const r = await answered();
    expect(await reasonOf(r, bash("npx vitest run math"))).not.toBeNull();
    expect(testCommandDenied(r.store, r.consumer())).toBe(true);

    await runHook("session-end", recorded("session-end", r.root), deps);
    await runHook("session-start", recorded("session-start", r.root, { source: "resume" }), deps);

    expect(await preToolUse(r, bash("npx vitest run math"))).toEqual(SILENT);
    expect(testCommandDenied(r.store, r.consumer())).toBe(true);
  });

  it("denies a resumed session once more when another session of the worktree was denied while it was ended", async () => {
    const r = await answered();
    expect(await reasonOf(r, bash("npx vitest run math"))).not.toBeNull();

    await runHook("session-end", recorded("session-end", r.root), deps);

    // Another session starts and is denied, pruning the ended session's mark on writeSlot.
    await runHook(
      "session-start",
      recorded("session-start", r.root, { session_id: OTHER_SESSION }),
      deps,
    );
    expect(
      await reasonOf(r, bash("npx vitest run math", { session_id: OTHER_SESSION })),
    ).not.toBeNull();

    await runHook("session-start", recorded("session-start", r.root, { source: "resume" }), deps);
    expect(await reasonOf(r, bash("npx vitest run math"))).not.toBeNull();
    expect(await preToolUse(r, bash("npx vitest run math"))).toEqual(SILENT);
  });

  it.each(["resume", "startup", "clear"] as const)(
    "runs a still-registered session's answered test command without denying again after session-start (%s)",
    async (source) => {
      const r = await answered();
      expect(await reasonOf(r, bash("npx vitest run math"))).not.toBeNull();

      await runHook("session-start", recorded("session-start", r.root, { source }), deps);

      expect(await preToolUse(r, bash("npx vitest run math"))).toEqual(SILENT);
      expect(testCommandDenied(r.store, r.consumer())).toBe(true);
    },
  );

  it("runs a session's answered test command without denying again after compaction", async () => {
    const r = await answered();
    expect(await reasonOf(r, bash("npx vitest run math"))).not.toBeNull();

    await runHook("session-start", recorded("session-start", r.root, { source: "compact" }), deps);

    expect(await preToolUse(r, bash("npx vitest run math"))).toEqual(SILENT);
    expect(testCommandDenied(r.store, r.consumer())).toBe(true);
  });
});
