import { describe, expect, it, onTestFinished, vi } from "vitest";
import {
  type AssemblyHost,
  type AssemblyParts,
  FAILED_START_RELEASE_CAP_MS,
} from "../../src/core/daemon/runner-assembly/assemble.js";
import type { DaemonRemote, LaneSpec } from "../../src/core/runner-host/remote/daemon-lane.js";
import type { RunnerAdapter } from "../../src/core/types/runner.js";
import { NO_TRAITS } from "../../src/core/types/runner-traits.js";

let nextParts: AssemblyParts | undefined;

vi.mock("../../src/core/daemon/runner-assembly/assemble.js", async (importOriginal) => {
  const actual =
    await importOriginal<typeof import("../../src/core/daemon/runner-assembly/assemble.js")>();
  return {
    ...actual,
    assembleRunners: (host: AssemblyHost, parts?: AssemblyParts) =>
      actual.assembleRunners(host, parts ?? nextParts),
  };
});

import { startDaemon } from "../../src/core/daemon/daemon.js";
import { createFixtureRepo, delay, waitFor } from "./helpers.js";

/*
 * Row 026-99 repair (spec 026 wave 35.5, review 0.1.734 B1/B2):
 * daemon-level pins for failed-start remote release cap, rejecting release,
 * stop during the capped wait, and uncapped clean stop.
 */

const CAP_LINE = "remote release did not finish in 30 s; left to the unused-machine prune";

function makeRepo() {
  const repo = createFixtureRepo();
  onTestFinished(repo.cleanup);
  return repo;
}

function makeFakeVitest(): NonNullable<AssemblyParts["vitest"]> {
  return async () => ({
    name: "vitest",
    adapterVersion: "0.0.0-test",
    traits: NO_TRAITS,
    invalidate: async () => ({ recreatedProjects: [] }),
    affected: async () => ({ direct: [], transitive: [] }),
    closure: async (testFile) => ({ testFile, paths: [] }),
    enumerate: async () => [],
    testFiles: async () => [],
    environment: async () => [],
    run: async () => ({
      end: "completed",
      durationMs: 0,
      results: [],
      completedFiles: [],
      fileErrors: [],
      failure: null,
    }),
    close: async () => {},
  });
}

function makeFakeRemote(config: {
  readonly onWrap?: () => void;
  readonly onRelease?: () => Promise<void>;
}) {
  let releaseCount = 0;
  const remote: DaemonRemote = {
    dormancy: {
      dormant: () => false,
      wake: () => {},
      waitsForLease: () => false,
      settled: async () => {},
      why: () => null,
      keptEagerBy: () => null,
    },
    wrap: <R extends RunnerAdapter>(spec: LaneSpec<R>): R => {
      config.onWrap?.();
      return spec.local;
    },
    sleepRemote: async () => ({ kind: "none", reason: "fake remote" }),
    beginExit: () => {},
    release: () => {
      releaseCount += 1;
      return config.onRelease ? config.onRelease() : Promise.resolve();
    },
  };
  return {
    factory: () => remote,
    getReleaseCount: () => releaseCount,
  };
}

describe("daemon failed-start remote release (row 026-99, wave 35.5)", () => {
  it("settles daemon.exited at the cap when a failed start's release never settles", async () => {
    expect(FAILED_START_RELEASE_CAP_MS).toBe(30_000);
    const repo = makeRepo();

    let finishRelease = () => {};
    const neverSettles = new Promise<void>((resolve) => {
      finishRelease = resolve;
    });

    const fakeRemote = makeFakeRemote({
      onWrap: () => {
        throw new Error("wrap boom");
      },
      onRelease: () => neverSettles,
    });
    nextParts = {
      vitest: makeFakeVitest(),
      remote: fakeRemote.factory,
      failedStartReleaseCapMs: 50,
    };
    onTestFinished(() => {
      nextParts = undefined;
    });

    const logs: string[] = [];
    const started = await startDaemon({
      root: repo.root,
      env: repo.env,
      log: (line) => logs.push(line),
    });
    if ("reason" in started) throw new Error(started.message);
    onTestFinished(async () => {
      finishRelease();
      await started.stop("stop-requested");
    });

    await waitFor(() => fakeRemote.getReleaseCount() === 1, 20_000, "failed-start release called");

    const outcome = await Promise.race([
      started.exited,
      delay(500).then(() => "still-waiting" as const),
    ]);

    expect(outcome).not.toBe("still-waiting");
    if (outcome === "still-waiting") return;
    expect(outcome.reason).toBe("start-failed");
    expect(outcome.code).toBe(1);
    expect(outcome.message).toBe("daemon exited: could not start: wrap boom");
    expect(logs.filter((line) => line === CAP_LINE)).toHaveLength(1);
    expect(fakeRemote.getReleaseCount()).toBe(1);
  });

  it("keeps the build exit text and logs the accepted shutdown diagnostic when a failed start's release rejects", async () => {
    const repo = makeRepo();

    const fakeRemote = makeFakeRemote({
      onWrap: () => {
        throw new Error("wrap boom");
      },
      onRelease: () => Promise.reject(new Error("release boom")),
    });
    nextParts = {
      vitest: makeFakeVitest(),
      remote: fakeRemote.factory,
    };
    onTestFinished(() => {
      nextParts = undefined;
    });

    const logs: string[] = [];
    const started = await startDaemon({
      root: repo.root,
      env: repo.env,
      log: (line) => logs.push(line),
    });
    if ("reason" in started) throw new Error(started.message);
    onTestFinished(async () => {
      await started.stop("stop-requested");
    });

    const exit = await started.exited;
    expect(exit.reason).toBe("start-failed");
    expect(exit.code).toBe(1);
    expect(exit.message).toBe("daemon exited: could not start: wrap boom");
    expect(logs).toContain("shutdown: runner.close failed: release boom");
    expect(logs).not.toContain(CAP_LINE);
    expect(fakeRemote.getReleaseCount()).toBe(1);
  });

  it("handles a stop requested during the capped wait with one release and one exit at the cap at the latest", async () => {
    const repo = makeRepo();

    let finishRelease = () => {};
    const neverSettles = new Promise<void>((resolve) => {
      finishRelease = resolve;
    });

    const fakeRemote = makeFakeRemote({
      onWrap: () => {
        throw new Error("wrap boom");
      },
      onRelease: () => neverSettles,
    });
    nextParts = {
      vitest: makeFakeVitest(),
      remote: fakeRemote.factory,
      failedStartReleaseCapMs: 80,
    };
    onTestFinished(() => {
      nextParts = undefined;
    });

    const logs: string[] = [];
    const started = await startDaemon({
      root: repo.root,
      env: repo.env,
      log: (line) => logs.push(line),
    });
    if ("reason" in started) throw new Error(started.message);
    onTestFinished(async () => {
      finishRelease();
      await started.stop("stop-requested");
    });

    await waitFor(() => fakeRemote.getReleaseCount() === 1, 20_000, "failed-start release entered");

    const stopPromise = started.stop("stop-requested");
    const outcome = await Promise.race([
      Promise.all([started.exited, stopPromise]),
      delay(500).then(() => "still-waiting" as const),
    ]);

    expect(outcome).not.toBe("still-waiting");
    if (outcome === "still-waiting") return;
    const [exit, stopExit] = outcome;
    expect(exit).toEqual(stopExit);
    expect(exit.reason).toBe("start-failed");
    expect(exit.code).toBe(1);
    expect(exit.message).toBe("daemon exited: could not start: wrap boom");
    expect(fakeRemote.getReleaseCount()).toBe(1);
    expect(logs.filter((line) => line === CAP_LINE)).toHaveLength(1);
  });

  it("does not cap a clean stop whose release is slow", async () => {
    const repo = makeRepo();

    let releaseFinished = false;
    const fakeRemote = makeFakeRemote({
      onRelease: async () => {
        await delay(120);
        releaseFinished = true;
      },
    });
    nextParts = {
      vitest: makeFakeVitest(),
      remote: fakeRemote.factory,
      failedStartReleaseCapMs: 30,
    };
    onTestFinished(() => {
      nextParts = undefined;
    });

    const logs: string[] = [];
    const started = await startDaemon({
      root: repo.root,
      env: repo.env,
      log: (line) => logs.push(line),
    });
    if ("reason" in started) throw new Error(started.message);
    onTestFinished(async () => {
      await started.stop("stop-requested");
    });

    await started.ready;
    const exit = await started.stop("stop-requested");

    expect(releaseFinished).toBe(true);
    expect(exit.reason).toBe("stop-requested");
    expect(exit.code).toBe(0);
    expect(logs).not.toContain(CAP_LINE);
    expect(fakeRemote.getReleaseCount()).toBe(1);
  });
});
