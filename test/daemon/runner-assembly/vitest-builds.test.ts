import { join } from "node:path";
import { describe, expect, it, onTestFinished } from "vitest";
import { assembleRunners } from "../../../src/core/daemon/runner-assembly/assemble.js";
import type { TestFileRef } from "../../../src/core/types/keys.js";
import { DEFAULT_POLICY, type Policy } from "../../../src/core/types/policy.js";
import {
  BESIDE_LANE_PREFIX,
  type RunOptions,
  SLOW_LANE_PREFIX,
} from "../../../src/core/types/runner.js";
import { createFakeHost, createFakeRemote, createFakeVitest } from "./host.js";

/*
 * Row 011-483 (design `runner-assembly.md`, decision 7; wave 143):
 * pins every difference across the three Vitest recovering-runner builds
 * (fast, lane, beside) and their shared local/remote options through
 * `assembleRunners(host, parts)` before folding them in `vitest.ts`.
 */

const REF: TestFileRef = { project: "", path: "test/a.test.ts" };

function runOptions(logDir: string, lane: string): RunOptions {
  return {
    runId: `run-${lane}`,
    logDir,
    timeoutMs: 60_000,
    lane,
  };
}

function configuredPolicy(): Policy {
  return {
    ...DEFAULT_POLICY,
    runner: { ...DEFAULT_POLICY.runner, tierSize: 6 },
    slow: { ...DEFAULT_POLICY.slow, include: ["test/slow/**"], maxWorkers: 3, maxParallel: 5 },
    checks: [
      {
        name: "e2e",
        runner: "vitest",
        tests: ["test/e2e/**"],
        at: "manual",
        limits: { maxWorkers: 7, maxParallel: 2 },
      },
    ],
  };
}

describe("Vitest runner builds in the runner assembly (row 011-483)", () => {
  it("pins childEnv, maxWorkers, note and optimizer for fast, slow, group and beside builds", async () => {
    const { repo, host } = createFakeHost({ policy: configuredPolicy() });
    const fakeVitest = createFakeVitest({ projects: [""] });

    const assembly = assembleRunners(host, {
      vitest: fakeVitest.create,
      remote: () => null,
    });
    const opened = await assembly.opened;
    onTestFinished(() => assembly.closeRunner());

    const logDir = join(repo.runtimeDir, "logs");
    await opened.loop.runner.run([REF], runOptions(logDir, `${SLOW_LANE_PREFIX}vitest`));
    await opened.loop.runner.run([REF], runOptions(logDir, "group:e2e:vitest"));
    await opened.loop.runner.run([REF], runOptions(logDir, `${BESIDE_LANE_PREFIX}vitest`));

    expect(fakeVitest.calls).toHaveLength(4);
    const [fast, slow, group, beside] = fakeVitest.calls;

    expect(fast?.childEnv).toEqual(host.children.envFor("vitest"));
    expect(fast?.maxWorkers).toBeUndefined();
    expect("maxWorkers" in (fast ?? {})).toBe(false);
    expect(typeof fast?.note).toBe("function");
    expect(typeof fast?.optimizer).toBe("function");

    expect(slow?.childEnv).toEqual(host.children.envFor(`${SLOW_LANE_PREFIX}vitest`));
    expect(slow?.maxWorkers).toBe(5);
    expect(typeof slow?.note).toBe("function");
    expect(typeof slow?.optimizer).toBe("function");

    expect(group?.childEnv).toEqual(host.children.envFor("group:e2e:vitest"));
    expect(group?.maxWorkers).toBe(7);
    expect(typeof group?.note).toBe("function");
    expect(typeof group?.optimizer).toBe("function");

    expect(beside?.childEnv).toEqual(host.children.envFor(`${BESIDE_LANE_PREFIX}vitest`));
    expect(beside?.maxWorkers).toBe(6);
    expect(typeof beside?.note).toBe("function");
    expect(typeof beside?.optimizer).toBe("function");
  });

  it("reads lane and beside workers when the runner is made, not when its instance is created", async () => {
    let policy: Policy = {
      ...DEFAULT_POLICY,
      runner: { ...DEFAULT_POLICY.runner, tierSize: 4 },
      slow: { ...DEFAULT_POLICY.slow, include: ["test/slow/**"], maxWorkers: 3, maxParallel: 2 },
    };
    const { repo, host } = createFakeHost({ policy: () => policy });
    const fakeVitest = createFakeVitest({ projects: [""] });

    const assembly = assembleRunners(host, {
      vitest: fakeVitest.create,
      remote: () => null,
    });
    const opened = await assembly.opened;
    onTestFinished(() => assembly.closeRunner());

    // Populate composite project ownership from the fast runner before failing lane creations.
    const logDir = join(repo.runtimeDir, "logs");
    await opened.loop.runner.environment();

    fakeVitest.setFailure(new Error("first start failed"));
    const slowFirst = await opened.loop.runner.run(
      [REF],
      runOptions(logDir, `${SLOW_LANE_PREFIX}vitest`),
    );
    const besideFirst = await opened.loop.runner.run(
      [REF],
      runOptions(logDir, `${BESIDE_LANE_PREFIX}vitest`),
    );
    expect(slowFirst.end).toBe("crashed");
    expect(besideFirst.end).toBe("crashed");

    // Change the live policy before the same runners retry instance creation.
    policy = {
      ...policy,
      runner: { ...policy.runner, tierSize: 11 },
      slow: { ...policy.slow, maxWorkers: 9, maxParallel: 9 },
    };
    await opened.loop.runner.invalidate([{ path: "vitest.config.ts", kind: "change" }]);

    fakeVitest.setFailure(null);
    const slowSecond = await opened.loop.runner.run(
      [REF],
      runOptions(logDir, `${SLOW_LANE_PREFIX}vitest`),
    );
    const besideSecond = await opened.loop.runner.run(
      [REF],
      runOptions(logDir, `${BESIDE_LANE_PREFIX}vitest`),
    );
    expect(slowSecond.end).toBe("completed");
    expect(besideSecond.end).toBe("completed");

    // Calls: [0] fast, [1] slow (failed), [2] beside (failed), [3] slow (retry), [4] beside (retry).
    expect(fakeVitest.calls).toHaveLength(5);
    expect(fakeVitest.calls[1]?.maxWorkers).toBe(3);
    expect(fakeVitest.calls[3]?.maxWorkers).toBe(3);
    expect(fakeVitest.calls[2]?.maxWorkers).toBe(4);
    expect(fakeVitest.calls[4]?.maxWorkers).toBe(4);
  });

  it("writes each build's failure note and writes the recovery note for the fast runner only", async () => {
    const { repo, host, notes } = createFakeHost({ policy: configuredPolicy() });
    const fakeVitest = createFakeVitest({ projects: [""] });
    fakeVitest.setFailure(new Error("fast broke"));

    const assembly = assembleRunners(host, {
      vitest: fakeVitest.create,
      remote: () => null,
    });
    const opened = await assembly.opened;
    onTestFinished(() => assembly.closeRunner());

    expect(notes.map((n) => n.text)).toEqual([
      "vitest could not start: fast broke; every check of this worktree is unknown until the config loads",
    ]);

    fakeVitest.setFailure(null);
    await opened.loop.runner.invalidate([{ path: "vitest.config.ts", kind: "change" }]);
    expect(notes.map((n) => n.text)).toEqual([
      "vitest could not start: fast broke; every check of this worktree is unknown until the config loads",
      "Vitest started after the config changed",
    ]);

    const logDir = join(repo.runtimeDir, "logs");
    await opened.loop.runner.environment();

    fakeVitest.setFailure(new Error("slow broke"));
    await opened.loop.runner.run([REF], runOptions(logDir, `${SLOW_LANE_PREFIX}vitest`));
    fakeVitest.setFailure(new Error("e2e broke"));
    await opened.loop.runner.run([REF], runOptions(logDir, "group:e2e:vitest"));
    fakeVitest.setFailure(new Error("beside broke"));
    await opened.loop.runner.run([REF], runOptions(logDir, `${BESIDE_LANE_PREFIX}vitest`));

    expect(notes.map((n) => n.text)).toEqual([
      "vitest could not start: fast broke; every check of this worktree is unknown until the config loads",
      "Vitest started after the config changed",
      "the slow tier's vitest could not start: slow broke",
      "group e2e: vitest could not start: e2e broke",
      "the tier beside a named wait's batch: vitest could not start: beside broke",
    ]);

    const countBeforeLaneRecovery = notes.length;
    await opened.loop.runner.invalidate([{ path: "vitest.config.ts", kind: "change" }]);
    fakeVitest.setFailure(null);
    const slowRecovered = await opened.loop.runner.run(
      [REF],
      runOptions(logDir, `${SLOW_LANE_PREFIX}vitest`),
    );
    const e2eRecovered = await opened.loop.runner.run(
      [REF],
      runOptions(logDir, "group:e2e:vitest"),
    );
    const besideRecovered = await opened.loop.runner.run(
      [REF],
      runOptions(logDir, `${BESIDE_LANE_PREFIX}vitest`),
    );
    expect(slowRecovered.end).toBe("completed");
    expect(e2eRecovered.end).toBe("completed");
    expect(besideRecovered.end).toBe("completed");
    expect(notes.slice(countBeforeLaneRecovery)).toEqual([]);
  });

  it("pins remote start options JSON and absence of optimizer for fast, slow and beside lanes", async () => {
    const { repo, host } = createFakeHost({ policy: configuredPolicy() });
    const fakeVitest = createFakeVitest({ projects: [""] });
    const fakeRemote = createFakeRemote({ forwardHere: true });

    const assembly = assembleRunners(host, {
      vitest: fakeVitest.create,
      remote: fakeRemote.factory,
    });
    const opened = await assembly.opened;
    onTestFinished(() => assembly.closeRunner());

    const logDir = join(repo.runtimeDir, "logs");
    await opened.loop.runner.run([REF], runOptions(logDir, `${SLOW_LANE_PREFIX}vitest`));
    await opened.loop.runner.run([REF], runOptions(logDir, `${BESIDE_LANE_PREFIX}vitest`));

    const vitestWraps = fakeRemote.wrapped.filter((spec) => spec.runner === "vitest");
    expect(vitestWraps).toHaveLength(3);
    const [fastWrap, slowWrap, besideWrap] = vitestWraps;

    const coverageField =
      opened.provider === null
        ? {}
        : { coverage: { provider: opened.provider, tempDir: host.opened.scratch.tempDir } };

    expect(JSON.stringify(fastWrap?.start.options)).toBe(
      JSON.stringify({
        childEnv: host.children.envFor("vitest"),
        ...coverageField,
      }),
    );
    expect(JSON.stringify(slowWrap?.start.options)).toBe(
      JSON.stringify({
        childEnv: host.children.envFor(`${SLOW_LANE_PREFIX}vitest`),
        maxWorkers: 5,
        ...coverageField,
      }),
    );
    expect(JSON.stringify(besideWrap?.start.options)).toBe(
      JSON.stringify({
        childEnv: host.children.envFor(`${BESIDE_LANE_PREFIX}vitest`),
        maxWorkers: 6,
        ...coverageField,
      }),
    );

    for (const wrap of vitestWraps) {
      expect("optimizer" in wrap.start).toBe(false);
      expect("optimizer" in wrap.start.options).toBe(false);
    }
  });
});
