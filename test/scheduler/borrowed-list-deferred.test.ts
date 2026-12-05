import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, expect, it, onTestFinished } from "vitest";
import { createCompositeRunner } from "../../src/core/daemon/composite-runner.js";
import { RunnerGate } from "../../src/core/scheduler/runner-gate.js";
import type { CheckGroup } from "../../src/core/types/check-groups.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import { type CatchUpFile, CatchUpRunner, catchUpRepo, catchUpSide } from "./catch-up-fixture.js";
import { groupPolicy, nodeTestGroup } from "./group-lanes-fixture.js";

/*
 * Row 011-487 (spec 011 C3, amended 2026-12-05): a start beside a deferred
 * runner keeps that runner's stored files with their stored lists until the
 * runner lists (`keepDeferred`, review 0.1.616-r2 N1), unkeyed. Such a list
 * may be another worktree's, so it needs no trust check there only because
 * the open walks it: the first explicit request opens the runner, the gate
 * marks its projects recreated, and the recheck refinement walks every file
 * of a recreated project whatever closure it holds (`fetchRunnerPart`,
 * `refinement.ts`). This pins that walk. Vitest at `manual` beside node:test
 * at `edit`.
 */

const UNIT: CheckGroup = { name: "unit", runner: "vitest", at: "manual" };
const A = "test/a.test.ts";
const B = "test/b.test.ts";
/** A path no file holds in this worktree: the borrowed list's resolved target. */
const ELSEWHERE = "src/only-on-b.ts";
const VITEST: readonly CatchUpFile[] = [
  { path: A, ms: 10, imports: ["src/core.ts"] },
  { path: B, ms: 10, imports: ["src/other.ts"] },
];
const NODE_TEST: CatchUpFile = {
  project: "nt",
  path: "nt/test/d.test.mjs",
  ms: 10,
  imports: ["src/core.ts"],
};

/** `runner` named `name`, as the daemon names its members, its closure calls recorded. */
function member(runner: CatchUpRunner, name: string, walked: string[]): RunnerAdapter {
  return new Proxy(runner, {
    get(target, key, receiver) {
      if (key === "name") return name;
      const value: unknown = Reflect.get(target, key, receiver);
      if (typeof value !== "function") return value;
      if (key === "closure") {
        return (ref: { path: string }) => {
          walked.push(ref.path);
          return value.call(target, ref) as unknown;
        };
      }
      return (...args: unknown[]) => value.apply(target, args) as unknown;
    },
  }) as RunnerAdapter;
}

async function mixed(repo = catchUpRepo([...VITEST, NODE_TEST], ["README.md"])) {
  const walked: string[] = [];
  const policy: Policy = {
    ...DEFAULT_POLICY,
    ...groupPolicy({ checks: [UNIT, nodeTestGroup("n", "edit", "nt")] }),
  };
  const gate = new RunnerGate(() => policy);
  const slotDir = mkdtempSync(join(tmpdir(), "squeal-011-487-slot-"));
  onTestFinished(() => rmSync(slotDir, { recursive: true, force: true }));
  const side = catchUpSide(repo, repo.main, {
    files: [...VITEST, NODE_TEST],
    hostSlots: 4,
    policy,
    wrapRunner: () =>
      createCompositeRunner(
        [
          member(new CatchUpRunner(VITEST), "vitest", walked),
          member(new CatchUpRunner([NODE_TEST]), "node-test", []),
        ],
        [],
        gate,
      ),
    scheduler: {
      slow: { slotDir, recheckMs: 50, cpus: () => 1, load: () => [0] },
      runnerGate: gate,
    },
  });
  await side.scheduler.start();
  await side.rest();
  return { side, walked, repo };
}

describe("a deferred runner's kept files and the borrowed list (row 011-487)", {
  timeout: 60_000,
}, () => {
  it("walks every kept file when the runner opens, a borrowed list not proven here among them", async () => {
    const first = await mixed();
    await first.side.scheduler.requestGroup("unit");
    await expect
      .poll(() => first.side.current(A) && first.side.current(B), { timeout: 20_000 })
      .toBe(true);
    await first.side.rest();
    await first.side.scheduler.close();

    // Another worktree walked A last: its list names a target that has no file here.
    const ref = { project: "", path: A };
    const own = first.side.store.testFiles.get(ref);
    expect(own).not.toBeNull();
    first.side.store.testFiles.put({
      testFile: ref,
      closure: {
        ...(own?.closure ?? { testFile: ref, complete: true, method: "" }),
        paths: [A, "src/core.ts", ELSEWHERE],
      },
      updatedAt: Date.now(),
      updatedBy: "b0rr0wedw0rkt7ee",
    });

    // A restart keeps Vitest's files unlisted; the explicit request opens Vitest.
    const { side, walked } = await mixed(first.repo);
    expect(walked, "no Vitest call at the restart").toEqual([]);
    expect(side.current(A), "kept unkeyed: never current from the borrowed list").toBe(false);
    await side.scheduler.requestGroup("unit");
    await expect.poll(() => side.current(A), { timeout: 20_000 }).toBe(true);
    await side.rest();
    expect([...walked].sort(), "the open walks every kept file").toEqual([A, B]);
    expect(side.store.testFiles.get(ref)?.closure.paths).not.toContain(ELSEWHERE);
    expect(side.store.testFiles.get(ref)?.updatedBy).toBe(side.worktreeId);
  });
});
