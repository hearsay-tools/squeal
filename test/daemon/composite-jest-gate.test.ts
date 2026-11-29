import { describe, expect, it, vi } from "vitest";
import { createCompositeRunner } from "../../src/core/daemon/composite-runner.js";
import * as deferredKeying from "../../src/core/scheduler/deferred-keying.js";
import { RunnerGate } from "../../src/core/scheduler/runner-gate.js";
import type { CheckGroup } from "../../src/core/types/check-groups.js";
import { DEFAULT_POLICY, type Policy } from "../../src/core/types/policy.js";
import type { InvalidatedPath, RunnerAdapter } from "../../src/core/types/runner.js";
import { NO_TRAITS } from "../../src/core/types/runner-traits.js";
import { groupPolicy, nodeTestGroup } from "../scheduler/group-lanes-fixture.js";

vi.mock("../../src/core/scheduler/deferred-keying.js", { spy: true });

/*
 * Spec 026 D24 (row 026-51): every Jest member is named `jest`. The gate
 * shuts it while the remote is dormant and no request holds it open, and
 * hands it what it missed at the wake; D1's deferral never shuts it, and
 * the policy is never asked about it.
 */

interface Fake extends RunnerAdapter {
  readonly calls: string[];
}

/** A member named `name` over one project `project` with one test file, each call recorded. */
function fake(name: string, project: string): Fake {
  const calls: string[] = [];
  const file = { project, path: `${project}/a.test.js` };
  return {
    name,
    adapterVersion: `${name}-1`,
    traits: NO_TRAITS,
    calls,
    invalidate: async (paths: readonly InvalidatedPath[]) => {
      calls.push(`invalidate ${paths.map((p) => p.path).join(",")}`);
      return { recreatedProjects: [] };
    },
    recheck: async () => {
      calls.push("recheck");
      return { recreatedProjects: [] };
    },
    affected: async (changed) => {
      calls.push(`affected ${changed.join(",")}`);
      return { direct: [], transitive: [] };
    },
    closure: async (testFile) => {
      calls.push(`closure ${testFile.path}`);
      return { testFile, paths: [testFile.path] };
    },
    enumerate: async () => [],
    testFiles: async () => {
      calls.push("testFiles");
      return [file];
    },
    environment: async () => {
      calls.push("environment");
      return [
        {
          project,
          runnerName: name,
          runnerVersion: "1.0.0",
          adapterVersion: `${name}-1`,
          resolvedConfig: "{}",
          files: [],
        },
      ];
    },
    run: async () => {
      throw new Error("not run here");
    },
    close: async () => {},
  };
}

const MANUAL: readonly CheckGroup[] = [
  { name: "unit", runner: "vitest", at: "manual" },
  nodeTestGroup("n", "manual"),
  { name: "p", runner: "pytest", at: "manual" },
];

/** A policy at `edit`, or with every check runner's group at `manual` (D1 defers each). */
function policyOf(deferEvery: boolean): Policy {
  return deferEvery ? { ...DEFAULT_POLICY, ...groupPolicy({ checks: MANUAL }) } : DEFAULT_POLICY;
}

/** A remote's dormancy, woken only by `wake`; `stuck`: `wake` leaves it dormant. */
function dormancy(stuck = false) {
  let woken = false;
  const wake = () => {
    woken = !stuck;
  };
  return { dormant: () => !woken, wake };
}

function setup(options: { remote?: "dormant" | "woken" | "stuck" | "none"; deferEvery?: boolean }) {
  const policy = policyOf(options.deferEvery ?? false);
  const gate = new RunnerGate(() => policy);
  const remote = options.remote ?? "dormant";
  if (remote !== "none") {
    const d = dormancy(remote === "stuck");
    if (remote === "woken") d.wake();
    gate.attachRemote({ dormancy: d });
  }
  const vitest = fake("vitest", "v");
  const jest = fake("jest", "j");
  const composite = createCompositeRunner([vitest, jest], [], gate);
  return { gate, vitest, jest, composite };
}

/** Every keying call of the composite, as the scheduler makes them. */
async function keyAll(composite: RunnerAdapter, path: string): Promise<void> {
  await composite.environment();
  await composite.testFiles();
  await composite.affected([path]);
  await composite.invalidate([{ path, kind: "change" }]);
}

describe("Jest members and the runner gate (spec 026 D24)", () => {
  it("a dormant remote shuts a Jest member and hands it what it missed at the wake", async () => {
    const { gate, jest, composite } = setup({});
    expect(gate.runnerOf("jest")).toBe("jest");
    expect(gate.shut("jest")).toBe(true);
    await keyAll(composite, "src/x.ts");
    await composite.recheck?.();
    expect(jest.calls, "no keying call while dormant").toEqual([]);

    gate.wakeRemote();
    expect(gate.shut("jest")).toBe(false);
    const { recreatedProjects } = await composite.invalidate([
      { path: "src/y.ts", kind: "change" },
    ]);
    expect(jest.calls.slice(0, 2), "the owed paths first, then the owed recheck").toEqual([
      "invalidate src/x.ts,src/y.ts",
      "recheck",
    ]);
    expect(recreatedProjects, "it missed calls: its projects count as recreated").toContain("j");
  });

  it("an explicit request's hold opens a Jest member while the remote stays dormant", async () => {
    const { gate, jest, composite } = setup({ remote: "stuck" });
    const hold = gate.hold(["vitest"]);
    expect(hold.runners).toContain("jest");
    await composite.testFiles();
    expect(jest.calls).toEqual(["testFiles"]);
    hold.release();
    expect(gate.shut("jest")).toBe(true);
    await composite.testFiles();
    expect(jest.calls, "shut again once released").toEqual(["testFiles"]);
  });

  it("a baseline's `keyed` clears what an open Jest member missed", async () => {
    const { gate } = setup({});
    gate.missed("jest", [{ path: "src/x.ts", kind: "change" }]);
    gate.wakeRemote();
    gate.keyed(["vitest"]);
    expect(gate.take("jest")).toEqual({ owed: { paths: [], recheck: false }, stale: false });
  });

  for (const remote of ["none", "woken"] as const) {
    it(`with ${remote === "none" ? "no" : "a woken"} remote, D1 never shuts a Jest member`, async () => {
      const spy = vi.mocked(deferredKeying.runnerKeyingDeferred);
      spy.mockClear();
      const { gate, vitest, jest, composite } = setup({ remote, deferEvery: true });
      expect(gate.shut("vitest"), "the policy defers every check runner").toBe(true);
      expect(gate.shut("jest")).toBe(false);
      await keyAll(composite, "src/x.ts");
      expect(vitest.calls).toEqual([]);
      expect(jest.calls).toEqual([
        "environment",
        "testFiles",
        "affected src/x.ts",
        "invalidate src/x.ts",
      ]);
      expect(gate.hold(["vitest", "nodeTest", "pytest"]).runners).not.toContain("jest");
      expect(spy.mock.calls.map(([, runner]) => runner)).not.toContain("jest");
    });
  }
});
