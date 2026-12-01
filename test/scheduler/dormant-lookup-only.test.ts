import { appendFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { createCompositeRunner } from "../../src/core/daemon/composite-runner.js";
import { keyingDeferred } from "../../src/core/scheduler/deferred-keying.js";
import { RunnerGate } from "../../src/core/scheduler/runner-gate.js";
import type { CheckGroup } from "../../src/core/types/check-groups.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import { type CatchUpFile, CatchUpRunner, catchUpRepo, catchUpSide } from "./catch-up-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";

/*
 * Row 026-95 (review 0.1.708 B1): under the default `baseline.onStart:
 * "lookup-only"`, a dormant remote (`start: "on-demand"`) owes the start's
 * baseline to its first wake. The live code edit that wakes it runs its
 * affected test files at that wake, as every later edit does, while a file
 * it does not reach stays lookup-only. A wake by a request, the paths a
 * start found changed (011 C9) and a policy that defers the runner keying
 * (spec 026 D1) queue nothing.
 */

const A = "test/a.test.ts";
const B = "test/b.test.ts";
const FILES: readonly CatchUpFile[] = [
  { path: A, ms: 10, imports: ["src/core.ts"] },
  { path: B, ms: 10, imports: ["src/other.ts"] },
];
const UNIT: CheckGroup = { name: "unit", runner: "vitest", at: "edit" };
const STOP: CheckGroup = { name: "s", runner: "vitest", at: "stop" };

/** A remote's dormancy as `remote/dormant.ts` gives it, its wakes counted. */
function fakeDormancy() {
  let woken = false;
  let wakes = 0;
  return {
    dormancy: {
      dormant: () => !woken,
      wake: () => {
        if (woken) return;
        woken = true;
        wakes++;
      },
    },
    wakes: () => wakes,
  };
}

interface SideOptions {
  readonly checks?: readonly CheckGroup[];
  readonly dirty?: string;
}

/** A new worktree, no earlier daemon, its remote dormant, under the default `lookup-only`. */
async function lookupOnlySide(options: SideOptions = {}) {
  const repo = catchUpRepo(FILES, ["docs/foo.md"]);
  if (options.dirty !== undefined) appendFileSync(join(repo.main, options.dirty), "// dirty\n");
  // The fixture's groups, or, for a deferred keying, the default runners with only `checks`.
  const groups = options.checks === undefined ? groupPolicy({ checks: [UNIT] }) : {};
  const policy: Policy = {
    ...DEFAULT_POLICY,
    ...groups,
    checks: options.checks ?? [UNIT],
    baseline: DEFAULT_POLICY.baseline,
  };
  expect(policy.baseline.onStart, "the default baseline").toBe("lookup-only");
  const gate = new RunnerGate(() => policy);
  const remote = fakeDormancy();
  gate.attachRemote(remote);
  const runner = new CatchUpRunner(FILES);
  const side = catchUpSide(repo, repo.main, {
    files: FILES,
    hostSlots: 4,
    policy,
    wrapRunner: () => createCompositeRunner([asVitest(runner)], [], gate),
    scheduler: { runnerGate: gate },
  });
  await side.scheduler.start();
  await side.rest();
  return { side, runner, remote, policy, gate };
}

/** `runner` as the daemon's `vitest` member. */
function asVitest(runner: CatchUpRunner): RunnerAdapter {
  return new Proxy(runner, {
    get(target, key, receiver) {
      if (key === "name") return "vitest";
      const value: unknown = Reflect.get(target, key, receiver);
      if (typeof value !== "function") return value;
      return (...args: unknown[]) => value.apply(target, args) as unknown;
    },
  }) as RunnerAdapter;
}

/** The test files `runner` ran, by path, in order. */
const ran = (runner: CatchUpRunner) =>
  runner.runs.flatMap((run) => run.files.map((file) => file.path));

describe("a dormant remote's first wake under lookup-only (row 026-95)", {
  timeout: 60_000,
}, () => {
  it("the waking code edit runs its affected file; an unaffected one stays lookup-only", async () => {
    const { side, runner, remote, policy, gate } = await lookupOnlySide();
    expect(gate.remoteDormant()).toBe(true);
    expect(keyingDeferred(policy), "a policy with tests at edit").toBe(false);

    await side.edit("watch", "src/core.ts");
    await side.rest();
    expect(remote.wakes(), "the code edit wakes it").toBe(1);
    await expect.poll(() => side.current(A), { timeout: 20_000 }).toBe(true);
    await side.rest();
    expect(ran(runner), "only the edit's file ran").toEqual([A]);
    expect(side.current(B), "the unedited file stays unknown").toBe(false);
  });

  it("a waiting read wakes it and queues nothing", async () => {
    const { side, runner, remote } = await lookupOnlySide();
    const answer = await side.scheduler.readers?.(["src/core.ts"]);
    await side.rest();
    expect(remote.wakes(), "a waiting read of a code path wakes it").toBe(1);
    expect(answer?.readers?.["src/core.ts"]?.map((ref) => ref.path)).toEqual([A]);
    expect(ran(runner), "no file ran").toEqual([]);
    expect(side.current(A)).toBe(false);
    expect(side.current(B)).toBe(false);
  });

  it("a code file dirty at start wakes it at start and queues nothing (011 C9)", async () => {
    const { side, runner, remote } = await lookupOnlySide({ dirty: "src/core.ts" });
    await side.rest();
    expect(remote.wakes(), "the dirty code file wakes it at start").toBe(1);
    expect(ran(runner), "the start's changed paths stay lookup-only").toEqual([]);
    expect(side.current(A)).toBe(false);

    // The next edit runs its file as any edit does.
    await side.edit("watch", "src/other.ts");
    await expect.poll(() => side.current(B), { timeout: 20_000 }).toBe(true);
    await side.rest();
    expect(ran(runner)).toEqual([B]);
  });

  it("with the runner keying deferred, an edit stays owed and a request's wake queues nothing", async () => {
    const { side, runner, remote, policy } = await lookupOnlySide({ checks: [STOP] });
    expect(keyingDeferred(policy), "no test group at edit").toBe(true);

    await side.edit("watch", "src/core.ts");
    await side.rest();
    expect(remote.wakes(), "a deferred keying's edit does not wake it").toBe(0);

    await side.scheduler.readers?.(["src/core.ts"]);
    await side.rest();
    expect(remote.wakes(), "the waiting read wakes it").toBe(1);
    expect(ran(runner), "the owed edit is no edit-time run").toEqual([]);
    expect(side.current(A)).toBe(false);
  });
});
