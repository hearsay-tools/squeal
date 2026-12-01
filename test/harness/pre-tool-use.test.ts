import { describe, expect, it } from "vitest";
import { readTurn } from "../../src/core/delivery/turn.js";
import { type HookName, runHook } from "../../src/harness/claude-code/hooks.js";
import type { HookResult } from "../../src/harness/claude-code/run.js";
import type { AdapterHookDeps } from "../../src/harness/shared/hook.js";
import { check, result } from "../state/helpers.js";
import { ADDS, FILE, recorded, type SquealRepo, SUBAGENT, squealRepo } from "./helpers.js";

/*
 * Task 001-93 (lessons, defect 14 after wave 10, case 5b): PreToolUse runs on
 * every tool, so a turn another Stop hook continued after Squeal's silent Stop
 * is a turn again before its first call runs. Deny-once stays on edits.
 */

const SILENT: HookResult = { stdout: "", stderr: "", exitCode: 0 };
const deps: AdapterHookDeps = { env: {}, ensureDaemon: async () => "alive" };

const BASH = { tool_name: "Bash", tool_input: { command: "sleep 15" } };
const READ = { tool_name: "Read", tool_input: { file_path: "/repo/src/math.ts" } };

const hook = (name: HookName, r: SquealRepo, overrides: object = {}) =>
  runHook(name, recorded(name, r.root, overrides), deps);

/** Registered with `math > adds` passing, then a regression the consumer was not told. */
async function regressed(): Promise<SquealRepo> {
  const r = squealRepo();
  r.apply(r.pass());
  await hook("session-start", r);
  r.apply(r.fail());
  return r;
}

/** Registered, a prompt and a silent Stop: idle, as another Stop hook's block leaves it. */
async function leftIdle(): Promise<SquealRepo> {
  const r = squealRepo();
  r.apply(r.pass());
  await hook("session-start", r);
  await hook("user-prompt-submit", r);
  expect(await hook("stop", r)).toEqual(SILENT);
  expect(readTurn(r.store, r.consumer()).turn).toBe("idle");
  return r;
}

describe("PreToolUse on every tool (task 001-93)", () => {
  it.each([
    ["Bash", BASH],
    ["Read", READ],
  ])("never denies %s, and leaves the regression for PostToolBatch", async (_, tool) => {
    const r = await regressed();
    expect(await hook("pre-tool-use", r, tool)).toEqual(SILENT);
    expect((await hook("post-tool-batch", r)).stdout).toContain("PASS -> FAIL");
  });

  it.each(["Edit", "Write", "NotebookEdit"])("denies %s once on a regression", async (tool) => {
    const r = await regressed();
    const deny = await hook("pre-tool-use", r, { tool_name: tool });
    expect(deny.stdout).toContain('"permissionDecision":"deny"');
    expect(await hook("pre-tool-use", r, { tool_name: tool })).toEqual(SILENT);
  });

  it.each([
    ["Bash, policy on", BASH, true],
    ["Bash, policy off", BASH, false],
    ["Edit, policy off", { tool_name: "Edit" }, false],
    ["Edit, policy on, nothing to deny", { tool_name: "Edit" }, true],
  ])("puts a consumer left idle in a turn: %s", async (_, tool, onRegression) => {
    const r = await leftIdle();
    r.policy({ interrupt: { onRegression } });
    expect(await hook("pre-tool-use", r, tool)).toEqual(SILENT);
    expect(readTurn(r.store, r.consumer()).turn).toBe("in-turn");
  });

  it("writes no turn for a consumer without a registration", async () => {
    const r = squealRepo();
    r.apply(r.pass());
    expect(await hook("pre-tool-use", r, BASH)).toEqual(SILENT);
    expect(r.store.consumers.get(r.consumer())).toBeNull();
    expect(r.store.meta.get(`turn:${r.worktreeId}`)).toBeNull();
  });

  it("ignores a fork: its tool call leaves the main agent idle", async () => {
    const r = await leftIdle();
    const fork = { ...BASH, agent_id: SUBAGENT, agent_type: "" };
    expect(await hook("pre-tool-use", r, fork)).toEqual(SILENT);
    expect(readTurn(r.store, r.consumer()).turn).toBe("idle");
  });
});

/*
 * Task 001-101 (lessons, defect 17): a `Write` of a plan file was denied by
 * 59 baseline failures of a worktree with no dependencies installed. Only a
 * `PASS -> FAIL` of a check this worktree knew passing denies, never a
 * first-seen failure, and nothing denies while no dependencies are installed.
 */
describe("PreToolUse denies only a PASS -> FAIL (task 001-101)", () => {
  const EDIT = { tool_name: "Write" };
  const denies = (out: HookResult) => out.stdout.includes('"permissionDecision":"deny"');

  it("denies nothing for 59 failures first observed by the baseline", async () => {
    const r = squealRepo();
    await hook("session-start", r);
    const checks = Array.from({ length: 59 }, (_, i) => check(`math > case ${i}`, FILE));
    r.store.checkpoints.start({
      id: "cp-base",
      worktreeId: r.worktreeId,
      revision: 1,
      kind: "baseline",
      testFiles: [FILE],
      startedAt: 1,
    });
    const failures = checks.map((c) =>
      result(c, "fail", { worktreeId: r.worktreeId, message: "Cannot find package 'vitest'" }),
    );
    r.store.transaction(() => r.store.results.putMany(failures));
    r.sink.applyResults(r.worktreeId, 1, failures, { checkpointId: "cp-base" });

    expect(await hook("pre-tool-use", r, EDIT)).toEqual(SILENT);
    const told = await hook("post-tool-batch", r);
    expect(told.stdout).toContain("found 59 failing checks");
  });

  it("denies nothing for a failing test written in this turn", async () => {
    const r = squealRepo();
    r.apply(r.pass());
    await hook("session-start", r);
    r.apply(r.fail(check("math > divides", FILE)));
    expect(await hook("pre-tool-use", r, EDIT)).toEqual(SILENT);
    expect((await hook("post-tool-batch", r)).stdout).toContain("math > divides");
  });

  it("denies once for an inherited pass that then fails here", async () => {
    const r = squealRepo();
    r.apply(result(ADDS, "pass", { worktreeId: "wt-elsewhere" }));
    await hook("session-start", r);
    r.apply(r.fail());
    const deny = await hook("pre-tool-use", r, EDIT);
    expect(denies(deny)).toBe(true);
    expect(deny.stdout).toContain("PASS -> FAIL");
    expect(await hook("pre-tool-use", r, EDIT)).toEqual(SILENT);
  });

  it("denies once for a pass inherited after registration that then fails here", async () => {
    const r = squealRepo();
    await hook("session-start", r);
    r.apply(result(ADDS, "pass", { worktreeId: "wt-elsewhere" }));
    r.apply(r.fail());
    expect(denies(await hook("pre-tool-use", r, EDIT))).toBe(true);
  });

  it.each([
    ["told the pass and the crash", true],
    ["registered before the pass and told neither", false],
  ])("denies once for a pass, a runner crash, then a failure: %s", async (_, told) => {
    const r = squealRepo();
    if (told) r.apply(r.pass());
    await hook("session-start", r);
    if (!told) r.apply(r.pass());
    r.sink.markUnknown(r.worktreeId, 2, [FILE], "runner crashed");
    if (told) expect((await hook("post-tool-batch", r)).stdout).toContain("PASS -> UNKNOWN");
    r.apply(r.fail());
    const deny = await hook("pre-tool-use", r, EDIT);
    expect(denies(deny)).toBe(true);
    expect(deny.stdout).toContain("PASS -> FAIL");
    expect(await hook("pre-tool-use", r, EDIT)).toEqual(SILENT);
  });

  it("denies nothing for a failure, a runner crash, then the failure again", async () => {
    const r = squealRepo();
    await hook("session-start", r);
    r.apply(r.fail());
    expect((await hook("post-tool-batch", r)).stdout).toContain("first observed");
    r.sink.markUnknown(r.worktreeId, 2, [FILE], "runner crashed");
    r.apply(r.fail());
    expect(await hook("pre-tool-use", r, EDIT)).toEqual(SILENT);
  });
});
