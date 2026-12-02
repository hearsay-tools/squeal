import { afterEach, describe, expect, it, vi } from "vitest";
import type { RunOptions, RunReport } from "../../src/core/types/runner.js";

/*
 * Spec 019 D3 (row 019-12) and spec 025 Wave 13 (row 025-46): a run's
 * processes take idle I/O (`ionice -c 3`) by the run's priority, not by its
 * lane's prefix, applied to the runner host before `run()` starts and restored
 * after (`hostWorkers`). A run that names no priority keeps today's: `"low"`
 * in a slow lane alone (spec 004 D2).
 */

const calls = vi.hoisted(() => ({
  ionice: [] as string[][],
}));

vi.mock("node:child_process", async (actual) => ({
  ...(await actual<typeof import("node:child_process")>()),
  execFile: (
    _file: string,
    args: string[],
    optsOrDone: unknown,
    maybeDone?: (error: unknown, stdout?: string) => void,
  ) => {
    const done =
      typeof optsOrDone === "function"
        ? (optsOrDone as (error: unknown, stdout?: string) => void)
        : maybeDone;
    calls.ionice.push(args);
    if (args[0] === "-p") done?.(null, "none: prio 0\n");
    else done?.(null, "");
    return { unref: () => {} };
  },
}));

const { runPriority } = await import("../../src/core/daemon/low-priority.js");
const { hostWorkers } = await import("../../src/core/runner-host/workers.js");

afterEach(() => {
  calls.ionice = [];
});

const REPORT: RunReport = {
  end: "completed",
  durationMs: 1,
  completedFiles: [],
  results: [],
  fileErrors: [],
  failure: null,
};

/** What `hostWorkers` did to I/O scheduling for a run in `lane` at `priority`. */
async function ran(lane: string, priority?: RunOptions["priority"]) {
  const options: RunOptions = {
    runId: "r",
    logDir: "/tmp/r",
    timeoutMs: null,
    lane,
    ...(priority === undefined ? {} : { priority }),
  };
  let idleBeforeRun = false;
  await hostWorkers(1234)(options, async () => {
    idleBeforeRun = calls.ionice.some(
      (args) => args[0] === "-c" && args[1] === "3" && args[2] === "-p" && args[3] === "1234",
    );
    return REPORT;
  });
  const restoredAfterRun = calls.ionice.some(
    (args) => args[0] === "-c" && args[1] === "0" && args[2] === "-p" && args[3] === "1234",
  );
  return { idleIo: idleBeforeRun, restored: restoredAfterRun };
}

describe("a run's priority (spec 019 D3, row 019-12)", () => {
  it("defaults to low in a slow lane alone, as before groups", () => {
    expect([
      runPriority(undefined, "slow:vitest"),
      runPriority(undefined, "slow:node-test"),
      runPriority(undefined, "vitest"),
      runPriority(undefined, "beside:vitest"),
      runPriority(undefined, "group:e2e:vitest"),
      runPriority("normal", "slow:vitest"),
      runPriority("low", "vitest"),
    ]).toEqual(["low", "low", "normal", "normal", "normal", "normal", "low"]);
  });

  describe.runIf(process.platform === "linux")("through hostWorkers", () => {
    it("gives a low run's host idle I/O in any lane and restores it after", async () => {
      expect(await ran("group:e2e:vitest", "low")).toEqual({ idleIo: true, restored: true });
      calls.ionice = [];
      expect(await ran("vitest", "low")).toEqual({ idleIo: true, restored: true });
    });

    it("leaves a normal run's I/O class alone, in a slow lane too", async () => {
      expect(await ran("slow:vitest", "normal")).toEqual({ idleIo: false, restored: false });
      calls.ionice = [];
      expect(await ran("group:e2e:vitest", "normal")).toEqual({ idleIo: false, restored: false });
    });

    it("keeps today's for a run that names none: idle I/O in a slow lane alone", async () => {
      expect(await ran("slow:vitest")).toEqual({ idleIo: true, restored: true });
      calls.ionice = [];
      expect(await ran("vitest")).toEqual({ idleIo: false, restored: false });
    });
  });
});
