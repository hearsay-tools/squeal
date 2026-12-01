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
 * Review 0.1.718 B1 (row 011-483): a Vitest remote start reads the lane's
 * mark (`children.envFor(lane)`) before the policy for its workers, as
 * `Daemon.#run` did before the move (`childEnv` before
 * `...instanceWorkers(lane)`). The values are equal either way, so only the
 * order of the two reads tells them apart.
 */

const REF: TestFileRef = { project: "", path: "test/a.test.ts" };

const POLICY: Policy = {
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

function runOptions(logDir: string, lane: string): RunOptions {
  return { runId: `run-${lane}`, logDir, timeoutMs: 60_000, lane };
}

describe("a Vitest remote start's reads (review 0.1.718 B1)", () => {
  it("reads the lane's mark, then the policy, for the fast, slow, group and beside lanes", async () => {
    const reads: string[] = [];
    const { repo, host } = createFakeHost({
      policy: () => {
        reads.push("policy");
        return POLICY;
      },
    });
    const envFor = host.children.envFor.bind(host.children);
    host.children.envFor = (lane) => {
      reads.push(`envFor:${lane}`);
      return envFor(lane);
    };
    // The last two reads before each Vitest wrap are its start's: nothing else reads between.
    const starts: string[][] = [];
    const fakeRemote = createFakeRemote({
      forwardHere: true,
      onWrap: (spec) => {
        if (spec.runner === "vitest") starts.push(reads.slice(-2));
      },
    });
    const assembly = assembleRunners(host, {
      vitest: createFakeVitest({ projects: [""] }).create,
      remote: fakeRemote.factory,
    });
    const opened = await assembly.opened;
    onTestFinished(() => assembly.closeRunner());

    const logDir = join(repo.runtimeDir, "logs");
    await opened.loop.runner.run([REF], runOptions(logDir, `${SLOW_LANE_PREFIX}vitest`));
    await opened.loop.runner.run([REF], runOptions(logDir, "group:e2e:vitest"));
    await opened.loop.runner.run([REF], runOptions(logDir, `${BESIDE_LANE_PREFIX}vitest`));

    expect(starts).toEqual([
      ["envFor:vitest", "policy"],
      [`envFor:${SLOW_LANE_PREFIX}vitest`, "policy"],
      ["envFor:group:e2e:vitest", "policy"],
      [`envFor:${BESIDE_LANE_PREFIX}vitest`, "policy"],
    ]);
  });
});
