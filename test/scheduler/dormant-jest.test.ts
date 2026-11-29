import { describe, expect, it } from "vitest";
import { createCompositeRunner } from "../../src/core/daemon/composite-runner.js";
import { RunnerGate } from "../../src/core/scheduler/runner-gate.js";
import type { CheckGroup } from "../../src/core/types/check-groups.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import { type CatchUpFile, CatchUpRunner, catchUpRepo, catchUpSide } from "./catch-up-fixture.js";
import { groupPolicy } from "./group-lanes-fixture.js";

/*
 * Spec 026 D24 (row 026-51): a dormant remote's start makes no keying call
 * to a Jest member either, a docs edit keeps it shut, and the wake lists
 * it with the rest. With the remote awake, a policy that defers Vitest still
 * keys the Jest member at start: D1 never shuts it.
 */

const VITEST: readonly CatchUpFile[] = [
  { path: "test/a.test.ts", ms: 10, imports: ["src/core.ts"] },
];
const JEST: readonly CatchUpFile[] = [
  { project: "j", path: "j/b.test.js", ms: 10, imports: ["src/core.ts"] },
];

const KEYING = ["environment", "testFiles", "closure", "invalidate", "affected", "recheck"];

/** `runner` as the daemon's member named `name`, each keying call counted. */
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

async function side(options: { dormant: boolean; unit: CheckGroup["at"] }) {
  const repo = catchUpRepo([...VITEST, ...JEST], ["docs/foo.md"]);
  const unit: CheckGroup = { name: "unit", runner: "vitest", at: options.unit };
  const policy: Policy = { ...DEFAULT_POLICY, ...groupPolicy({ checks: [unit] }) };
  const gate = new RunnerGate(() => policy);
  let woken = !options.dormant;
  const wake = () => {
    woken = true;
  };
  gate.attachRemote({ dormancy: { dormant: () => !woken, wake } });
  const vitest = new Map<string, number>();
  const jest = new Map<string, number>();
  const s = catchUpSide(repo, repo.main, {
    files: [...VITEST, ...JEST],
    hostSlots: 4,
    policy,
    wrapRunner: () =>
      createCompositeRunner(
        [
          counted(new CatchUpRunner(VITEST), "vitest", vitest),
          counted(new CatchUpRunner(JEST), "jest", jest),
        ],
        [],
        gate,
      ),
    scheduler: { runnerGate: gate },
  });
  await s.scheduler.start();
  await s.rest();
  return { side: s, vitest, jest, gate };
}

describe("a Jest member at a dormant start (spec 026 D24)", { timeout: 60_000 }, () => {
  it("gets no keying call while dormant and is listed at the wake", async () => {
    const { side: s, jest, gate } = await side({ dormant: true, unit: "edit" });
    expect(gate.remoteDormant()).toBe(true);
    expect(Object.fromEntries(jest), "no Jest keying call at start").toEqual({});

    await s.edit("watch", "docs/foo.md");
    await s.rest();
    expect(Object.fromEntries(jest), "a docs edit keeps it shut").toEqual({});

    await s.edit("watch", "src/core.ts");
    await s.rest();
    expect(gate.remoteDormant()).toBe(false);
    expect(jest.get("testFiles"), "the wake lists it").toBeGreaterThan(0);
  });

  it("with the remote awake, a policy deferring Vitest still keys Jest at start", async () => {
    const { vitest, jest } = await side({ dormant: false, unit: "manual" });
    expect(jest.get("testFiles"), "Jest is never deferred by D1").toBeGreaterThan(0);
    expect(Object.fromEntries(vitest), "Vitest waits for a request").toEqual({});
  });
});
