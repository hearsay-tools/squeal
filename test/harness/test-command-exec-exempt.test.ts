import { describe, expect, it } from "vitest";
import { testCommandDenied } from "../../src/core/delivery/test-command-denied.js";
import { omittedTestFilesMetaKey } from "../../src/core/scheduler/omitted-test-files.js";
import { DEFAULT_POLICY } from "../../src/core/types/policy.js";
import { runHook } from "../../src/harness/claude-code/hooks.js";
import type { HookResult } from "../../src/harness/claude-code/run.js";
import type { AdapterHookDeps } from "../../src/harness/shared/hook.js";
import { recognizeTestCommand } from "../../src/harness/shared/test-command.js";
import { commandContext } from "../../src/runners/descriptions.js";
import { recorded, type SquealRepo, squealRepo } from "./helpers.js";

/*
 * Spec 030 D7.1: `squeal exec` and `squeal hold` stay exempt from spec 005
 * D8's deny. A test command wrapped in either is the agent's explicit manual
 * run (a flake stress loop, a diagnostic on a passing test), so it runs even
 * when Squeal holds a current result for every file it names; the same
 * command run raw is still denied once.
 */

const SILENT: HookResult = { stdout: "", stderr: "", exitCode: 0 };
const deps: AdapterHookDeps = { env: {}, ensureDaemon: async () => "alive" };
const ON = { testCommand: { denyWhenCurrent: true } };

/** Each wrapper of a test command 005 D8 recognizes when run raw. */
const WRAPPED = [
  "squeal exec -- vitest run",
  "squeal exec -- npx vitest run",
  "squeal exec --max 5m -- pnpm exec vitest run test/foo.test.ts",
  "squeal exec --max=5m -- npx vitest run src/math.test.ts",
  "squeal exec -- npm test",
  "squeal hold -- vitest run",
  "squeal hold --max 10m -- npx vitest run math",
  "squeal hold -- npm run test",
  "/opt/squeal/bin/squeal exec -- vitest run",
  "/opt/squeal/bin/squeal hold -- npx vitest run src/math.test.ts",
  "npx squeal exec -- vitest run",
  "node plugins/claude-code/dist/squeal.mjs exec -- vitest run",
];

const bash = (command: string) => ({ tool_name: "Bash", tool_input: { command } });

const preToolUse = (r: SquealRepo, command: string) =>
  runHook("pre-tool-use", recorded("pre-tool-use", r.root, bash(command)), deps);

/** Registered, `math > adds` passing and current, every test file listed; the deny on. */
async function answered(): Promise<SquealRepo> {
  const r = squealRepo();
  r.store.meta.set(omittedTestFilesMetaKey(r.worktreeId), "0");
  r.apply(r.pass());
  r.policy(ON);
  await runHook("session-start", recorded("session-start", r.root), deps);
  return r;
}

describe("squeal exec and squeal hold are exempt from the test-command deny (spec 030 D7.1)", () => {
  const { root } = squealRepo();
  const context = commandContext(DEFAULT_POLICY, root, root);

  it("recognizes the raw commands it wraps", () => {
    expect(recognizeTestCommand("vitest run", context)).toEqual({ runner: "vitest", filters: [] });
    expect(recognizeTestCommand("npx vitest run math", context)).toEqual({
      runner: "vitest",
      filters: ["math"],
    });
  });

  it.each(WRAPPED)("recognizes no test command in %s", (command) => {
    expect(recognizeTestCommand(command, context)).toBeNull();
  });

  it("runs each wrapped command while every file it names is current", async () => {
    const r = await answered();
    for (const command of WRAPPED) expect(await preToolUse(r, command)).toEqual(SILENT);
    expect(testCommandDenied(r.store, r.consumer())).toBe(false);
  });

  it("still denies the same command run raw, after the wrapped runs", async () => {
    const r = await answered();
    expect(await preToolUse(r, "squeal exec -- npx vitest run math")).toEqual(SILENT);
    expect(await preToolUse(r, "squeal hold -- npx vitest run math")).toEqual(SILENT);
    const out = await preToolUse(r, "npx vitest run math");
    expect(out.stdout).toContain('"permissionDecision":"deny"');
    expect(testCommandDenied(r.store, r.consumer())).toBe(true);
  });
});
