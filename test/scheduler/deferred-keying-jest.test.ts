import { describe, expect, it } from "vitest";
import { createCompositeRunner } from "../../src/core/daemon/composite-runner.js";
import { fileRunners } from "../../src/core/scheduler/deferred-keying.js";
import { RunnerGate } from "../../src/core/scheduler/runner-gate.js";
import type { CheckGroup } from "../../src/core/types/check-groups.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import { type CatchUpFile, CatchUpRunner, catchUpRepo, catchUpSide } from "./catch-up-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";

/*
 * Card 10 (row 011-450): under deferred keying, a request for a Jest file
 * opens no deferred Vitest member. `fileRunners` keeps grouped kinds only, so
 * a Jest project does not read as Vitest.
 */

const VITEST_FILE: CatchUpFile = { path: "test/a.test.ts", ms: 10, imports: ["src/core.ts"] };
const JEST_FILE: CatchUpFile = {
  project: "web",
  path: "web/app.test.js",
  ms: 10,
  imports: ["src/core.ts"],
};
const VITEST_REF: TestFileRef = { project: "", path: VITEST_FILE.path };
const JEST_REF: TestFileRef = { project: "web", path: JEST_FILE.path };

const KEYING = ["environment", "testFiles", "closure", "invalidate", "affected", "recheck"];

function counted(runner: CatchUpRunner, name: string, counts: Map<string, number>): RunnerAdapter {
  return new Proxy(runner, {
    get(target, key, receiver) {
      if (key === "name") return name;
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

function mixedPolicy(): Policy {
  const unit: CheckGroup = { name: "unit", runner: "vitest", at: "manual" };
  return {
    ...DEFAULT_POLICY,
    ...groupPolicy({ checks: [unit] }),
    jest: [
      {
        name: "web",
        config: "web/jest.config.js",
        include: [],
        exclude: [],
        args: [],
        env: {},
      },
    ],
  };
}

describe("deferred keying beside a Jest project (row 011-450)", { timeout: 60_000 }, () => {
  it("a promote or focus request for a Jest file opens no deferred Vitest member", async () => {
    const policy = mixedPolicy();
    expect(fileRunners(policy, [JEST_REF])).toEqual([]);
    expect(fileRunners(policy, [VITEST_REF])).toEqual(["vitest"]);

    const repo = catchUpRepo([VITEST_FILE, JEST_FILE], ["README.md"]);
    const gate = new RunnerGate(() => policy);
    const vitest = new Map<string, number>();
    const jest = new Map<string, number>();
    const side = catchUpSide(repo, repo.main, {
      files: [VITEST_FILE, JEST_FILE],
      hostSlots: 4,
      policy,
      wrapRunner: () =>
        createCompositeRunner(
          [
            counted(new CatchUpRunner([VITEST_FILE]), "vitest", vitest),
            counted(new CatchUpRunner([JEST_FILE]), "jest", jest),
          ],
          [],
          gate,
        ),
      scheduler: { runnerGate: gate },
    });

    await side.scheduler.start();
    await side.rest();
    expect(Object.fromEntries(vitest), "Vitest is deferred at start").toEqual({});
    expect(jest.get("environment"), "Jest is keyed at start").toBeGreaterThan(0);

    await side.scheduler.promote([JEST_REF], 5_000);
    await side.rest();
    expect(Object.fromEntries(vitest), "promote of a Jest file opens no Vitest").toEqual({});

    if (side.scheduler.focus === undefined) throw new Error("expected scheduler.focus");
    await side.scheduler.focus([JEST_REF], ["renders"], 5_000);
    await side.rest();
    expect(Object.fromEntries(vitest), "focus of a Jest file opens no Vitest").toEqual({});

    // Sanity check: promoting a Vitest file still opens the deferred Vitest member.
    await side.scheduler.promote([VITEST_REF], 5_000);
    await side.rest();
    expect(vitest.get("environment"), "promote of a Vitest file opens Vitest").toBeGreaterThan(0);
  });
});
