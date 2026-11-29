import { describe, expect, it } from "vitest";
import { createCompositeRunner } from "../../src/core/daemon/composite-runner.js";
import { RunnerGate } from "../../src/core/scheduler/runner-gate.js";
import type { CheckGroup } from "../../src/core/types/check-groups.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import {
  type CatchUpFile,
  type CatchUpRepo,
  CatchUpRunner,
  catchUpRepo,
  catchUpSide,
} from "./catch-up-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";

/*
 * Spec 026 D21.3, D21.4 (row 026-54): a stack under `whenFull: "wait"`
 * whose wake found no pool free stays dormant and waits for a lease.
 * The scheduler keeps the work owed and makes no runner call; requests
 * answer at once; once a lease is claimed (`RunnerGate.remoteBound`) the
 * owed work runs with no new edit.
 */

const A = "test/a.test.ts";
const B = "test/b.test.ts";
const FILES: readonly CatchUpFile[] = [
  { path: A, ms: 10, imports: ["src/core.ts"] },
  { path: B, ms: 10, imports: ["src/other.ts"] },
];
const UNIT: CheckGroup = { name: "unit", runner: "vitest", at: "edit" };
const STOP: CheckGroup = { name: "s", runner: "vitest", at: "stop", tests: [B] };
const KEYING = ["environment", "testFiles", "closure", "invalidate", "affected", "recheck", "run"];

function counted(runner: CatchUpRunner, counts: Map<string, number>): RunnerAdapter {
  return new Proxy(runner, {
    get(target, key, receiver) {
      if (key === "name") return "vitest";
      const value: unknown = Reflect.get(target, key, receiver);
      if (typeof value !== "function") return value;
      return (...args: unknown[]) => {
        if (typeof key === "string" && KEYING.includes(key)) {
          counts.set(key, (counts.get(key) ?? 0) + 1);
        }
        return value.apply(target, args) as unknown;
      };
    },
  }) as RunnerAdapter;
}

/** A stack's dormancy as the pool router gives it: each wake walks; bound once a lease is free. */
function stackDormancy() {
  let free = false;
  let bound = false;
  let walks = 0;
  return {
    dormancy: {
      dormant: () => !bound,
      wake: async () => {
        if (bound) return;
        walks++;
        await new Promise((resolve) => setTimeout(resolve, 5));
        if (free) bound = true;
      },
      waitsForLease: () => true,
      settled: () => Promise.resolve(),
    },
    walks: () => walks,
    /** Another worktree's exit freed a lease and the timer's walk bound it. */
    bindLater: () => {
      free = true;
      bound = true;
    },
  };
}

async function waitingSide(checks: readonly CheckGroup[] = [UNIT], repo?: CatchUpRepo) {
  const shared = repo ?? catchUpRepo(FILES, ["docs/foo.md"]);
  const policy: Policy = { ...DEFAULT_POLICY, ...groupPolicy({ checks }) };
  const gate = new RunnerGate(() => policy);
  const stack = stackDormancy();
  gate.attachRemote(stack);
  const counts = new Map<string, number>();
  const runner = new CatchUpRunner(FILES);
  const side = catchUpSide(shared, shared.main, {
    files: FILES,
    hostSlots: 4,
    policy,
    wrapRunner: () => createCompositeRunner([counted(runner, counts)], [], gate),
    scheduler: { runnerGate: gate },
  });
  await side.scheduler.start();
  await side.rest();
  return { side, counts, stack, gate };
}

const calls = (counts: Map<string, number>) => Object.fromEntries(counts);

describe('a stack waiting for a lease (spec 026 D21.3, D21.4, whenFull "wait")', {
  timeout: 60_000,
}, () => {
  it("a code edit walks, finds no pool free, and keeps the work owed with no runner call", async () => {
    const { side, counts, stack, gate } = await waitingSide();
    await side.edit("watch", "src/core.ts");
    await side.rest();
    expect(stack.walks(), "the code edit walks the stack").toBe(1);
    expect(gate.remoteDormant()).toBe(true);
    expect(calls(counts), "no runner call, no local runner host").toEqual({});

    // Another worktree's exit frees a lease: the owed work runs with no new edit.
    stack.bindLater();
    gate.remoteBound();
    await side.rest();
    expect(counts.get("testFiles"), "the owed catch-up lists the files").toBeGreaterThan(0);
    await expect.poll(() => side.current(A) && side.current(B), { timeout: 20_000 }).toBe(true);
  });

  it("squeal run, a named wait and Stop answer at once while waiting", async () => {
    const { side, counts, stack, gate } = await waitingSide([STOP, UNIT]);
    await side.edit("watch", "src/core.ts");
    await side.rest();
    const started = Date.now();
    await side.scheduler.requestFullSuite();
    const answer = await side.scheduler.readers?.(["src/core.ts"], "wait");
    side.scheduler.nudge();
    await side.rest();
    expect(Date.now() - started, "no request holds for a lease").toBeLessThan(5_000);
    expect(answer?.revision).toBeGreaterThan(0);
    expect(stack.walks(), "each request walks again").toBeGreaterThan(1);
    expect(calls(counts)).toEqual({});

    stack.bindLater();
    gate.remoteBound();
    await expect.poll(() => side.current(A) && side.current(B), { timeout: 20_000 }).toBe(true);
  });
});
