import { execFileSync, spawn, spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { getPriority, tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { describe, expect, it, onTestFinished } from "vitest";
import { afterEachRun, EscapedChildren, type RunSweeper } from "../../src/core/daemon/escaped.js";
import { runFullCheck } from "../../src/core/daemon/full-check.js";
import * as lowPriority from "../../src/core/daemon/low-priority.js";
import {
  idleIoSpawnSpec,
  ioClassRestoreArgs,
  lowerProcess,
  setTestNice,
  TEST_NICE,
  testNice,
} from "../../src/core/daemon/low-priority.js";
import { loadPolicy } from "../../src/core/daemon/policy.js";
import { hostWorkers } from "../../src/core/runner-host/workers.js";
import { storePaths } from "../../src/core/store/paths.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import type { TestFileRef } from "../../src/core/types/keys.js";
import type { RunnerAdapter, RunOptions, RunReport } from "../../src/core/types/runner.js";
import { NO_TRAITS } from "../../src/core/types/runner-traits.js";
import { open } from "../store/helpers.js";

const REPO = resolve(import.meta.dirname, "../..");

/** A sleeper child process, killed when the test ends. */
function sleeper(): number {
  const child = spawn(process.execPath, ["-e", "setTimeout(() => {}, 30_000)"], {
    stdio: "ignore",
  });
  onTestFinished(() => {
    child.kill("SIGKILL");
  });
  if (child.pid === undefined) throw new Error("no sleeper");
  return child.pid;
}

/** `ionice` is available on this Linux host. */
const hasIonice =
  process.platform === "linux" && spawnSync("ionice", ["-p", String(process.pid)]).status === 0;

/** `pid`'s I/O scheduling class, as `ionice` prints it. */
function ioClass(pid: number): string {
  return execFileSync("ionice", ["-p", String(pid)], { encoding: "utf8" }).trim();
}

const EMPTY_REPORT: RunReport = {
  end: "completed",
  durationMs: 0,
  completedFiles: [],
  results: [],
  fileErrors: [],
  failure: null,
};

function stubRunner(run: RunnerAdapter["run"]): RunnerAdapter {
  return {
    name: "vitest",
    adapterVersion: "test",
    traits: NO_TRAITS,
    invalidate: async () => ({ recreatedProjects: [] }),
    affected: async () => ({ direct: [], transitive: [] }),
    closure: async (testFile: TestFileRef) => ({ testFile, paths: [] }),
    enumerate: async () => [],
    testFiles: async () => [],
    environment: async () => [],
    run,
    close: async () => {},
  };
}

function runOptions(lane = "vitest", priority?: "normal" | "low"): RunOptions {
  return {
    runId: "run-1",
    logDir: tmpdir() as AbsolutePath,
    timeoutMs: null,
    lane,
    ...(priority === undefined ? {} : { priority }),
  };
}

describe("low-priority: no periodic walks run (025-46)", () => {
  it("exports no lowerWhile and EscapedChildren has no carriers orphan walk", () => {
    expect("lowerWhile" in lowPriority).toBe(false);
    expect("carriers" in EscapedChildren.prototype).toBe(false);
  });

  it("no look runs in afterEachRun or hostWorkers during an active run", async () => {
    const children = new EscapedChildren();
    const sweeper = new Proxy<RunSweeper>(
      {
        mark: () => children.mark(),
        envFor: (lane) => children.envFor(lane),
        afterRun: (lane, since, alone, runId, overlapped) =>
          children.afterRun(lane, since, alone, runId, overlapped),
      },
      {
        get(target, prop, receiver) {
          if (prop === "carriers") throw new Error("orphan lowering look must not be called");
          return Reflect.get(target, prop, receiver);
        },
      },
    );
    const base = getPriority();
    let seenDuringAfterEach = -1;
    const wrapped = afterEachRun(
      stubRunner(async (_files, options) => {
        const child = spawn(process.execPath, ["-e", "setTimeout(() => {}, 30_000)"], {
          env: { ...process.env, ...options.childEnv },
          stdio: "ignore",
        });
        onTestFinished(() => {
          child.kill("SIGKILL");
        });
        await sleep(300);
        if (child.pid !== undefined) seenDuringAfterEach = getPriority(child.pid);
        child.kill("SIGKILL");
        return EMPTY_REPORT;
      }),
      sweeper,
      () => {},
    );
    await wrapped.run([], runOptions("fast"));
    expect(seenDuringAfterEach).toBe(base);

    const around = hostWorkers();
    let seenDuringHostWorkers = -1;
    await around({ ...runOptions("fast"), childEnv: children.envFor("fast") }, async () => {
      const child = spawn(process.execPath, ["-e", "setTimeout(() => {}, 30_000)"], {
        env: { ...process.env, ...children.envFor("fast") },
        stdio: "ignore",
      });
      onTestFinished(() => {
        child.kill("SIGKILL");
      });
      await sleep(300);
      if (child.pid !== undefined) seenDuringHostWorkers = getPriority(child.pid);
      child.kill("SIGKILL");
      return EMPTY_REPORT;
    });
    expect(seenDuringHostWorkers).toBe(base);
  });
});

describe("lowerProcess and runner.nice (025-46)", () => {
  it("lowers a child to the configured nice and skips a child already at or above it", () => {
    const base = getPriority();
    const higher = Math.min(19, Math.max(TEST_NICE, base + 2));
    const lower = Math.min(19, higher + 2);
    const pid = sleeper();
    lowerProcess(pid, higher);
    expect(getPriority(pid)).toBe(higher);
    lowerProcess(pid, lower);
    expect(getPriority(pid)).toBe(lower);
    // Calling with a smaller nice never raises the priority back up.
    lowerProcess(pid, higher);
    expect(getPriority(pid)).toBe(lower);
  });

  it("a value of 0 never raises a priority", () => {
    const base = getPriority();
    const lowered = Math.min(19, base + 4);
    const pid = sleeper();
    lowerProcess(pid, lowered);
    expect(getPriority(pid)).toBe(lowered);
    // Explicit 0 leaves the already-lowered child untouched.
    lowerProcess(pid, 0);
    expect(getPriority(pid)).toBe(lowered);

    // Process default 0 via setTestNice also leaves priorities untouched.
    const previous = testNice();
    onTestFinished(() => setTestNice(previous));
    setTestNice(0);
    const fresh = sleeper();
    lowerProcess(fresh);
    expect(getPriority(fresh)).toBe(base);
  });

  it("applies runner.nice to runFullCheck and leaves priority alone at 0", async () => {
    const dir = mkdtempSync(join(tmpdir(), "squeal-full-check-nice-"));
    onTestFinished(() => rmSync(dir, { recursive: true, force: true }));
    const commonDir = dir as AbsolutePath;
    open(commonDir);
    const base = getPriority();
    const target = Math.min(19, base < 10 ? 10 : base + 3);

    for (const [configured, expected] of [
      [target, target],
      [0, base],
    ] as const) {
      const check = runFullCheck(storePaths(commonDir).database, undefined, configured);
      if (check.pid === undefined) throw new Error("no check process");
      process.kill(check.pid, "SIGSTOP");
      try {
        expect(getPriority(check.pid)).toBe(expected);
      } finally {
        process.kill(check.pid, "SIGCONT");
      }
      expect(await check.done).toEqual({ ok: true });
    }
  });
});

describe("hostWorkers: ionice -c 3 on Linux without a walk (025-46)", () => {
  it("parses ionice readings into restore arguments", () => {
    expect(ioClassRestoreArgs("idle")).toBeNull();
    expect(ioClassRestoreArgs("none: prio 0")).toEqual(["-c", "0"]);
    expect(ioClassRestoreArgs("best-effort: prio 4")).toEqual(["-c", "2", "-n", "4"]);
    expect(ioClassRestoreArgs("realtime: prio 2")).toEqual(["-c", "1", "-n", "2"]);
    expect(ioClassRestoreArgs(null)).toEqual(["-c", "0"]);
  });

  it("wraps low process-runner spawns with ionice -c 3 -- when permitted and skips otherwise", () => {
    expect(idleIoSpawnSpec("/usr/bin/node", ["a.mjs"], true, "/usr/bin/ionice")).toEqual({
      command: "/usr/bin/ionice",
      args: ["-c", "3", "--", "/usr/bin/node", "a.mjs"],
      wrapped: true,
    });
    expect(idleIoSpawnSpec("/usr/bin/node", ["a.mjs"], false, "/usr/bin/ionice")).toEqual({
      command: "/usr/bin/node",
      args: ["a.mjs"],
      wrapped: false,
    });
    // Missing or refused ionice: runs proceed without it.
    expect(idleIoSpawnSpec("/usr/bin/node", ["a.mjs"], true, null)).toEqual({
      command: "/usr/bin/node",
      args: ["a.mjs"],
      wrapped: false,
    });
  });

  it.runIf(hasIonice)(
    "gives a low run's children idle I/O from spawn and restores the host's I/O class after",
    async () => {
      const before = ioClass(process.pid);
      const around = hostWorkers(process.pid);
      let childIoDuringLow = "";
      await around(runOptions("slow:vitest", "low"), async () => {
        const out = execFileSync("ionice", [], { encoding: "utf8" }).trim();
        childIoDuringLow = out;
        return EMPTY_REPORT;
      });
      expect(childIoDuringLow).toBe("idle");
      expect(ioClass(process.pid)).toBe(before);
    },
  );
});

describe("runner.nice policy validation and reference (025-46)", () => {
  const rootWith = (json: string): string => {
    const dir = mkdtempSync(join(tmpdir(), "squeal-nice-policy-"));
    onTestFinished(() => rmSync(dir, { recursive: true, force: true }));
    writeFileSync(join(dir, "squeal.config.json"), json);
    return dir;
  };

  it("accepts integers from 0 to 19 and defaults to 10", () => {
    expect(loadPolicy(rootWith("{}")).policy.runner.nice).toBe(10);
    for (const value of [0, 1, 10, 19]) {
      const { policy, problems } = loadPolicy(
        rootWith(JSON.stringify({ runner: { nice: value } })),
      );
      expect(problems).toEqual([]);
      expect(policy.runner.nice).toBe(value);
    }
  });

  it("a value that is not an integer from 0 to 19 is a policy error naming runner.nice", () => {
    for (const bad of ["20", "-1", "1.5", '"10"', "null", "true"]) {
      const { policy, problems } = loadPolicy(rootWith(`{"runner": {"nice": ${bad}}}`));
      expect(problems).toEqual([`"runner.nice" must be an integer from 0 to 19, got ${bad}`]);
      expect(policy.runner.nice).toBe(10);
    }
  });

  it("documents runner.nice verbatim in policy.md and its mirrors", () => {
    const expectedRow =
      "| `runner.nice` | `10` | The niceness, 0 to 19, that Squeal's test processes and the process that runs them start at, so tests yield the CPU to your own work; `0` runs them at the daemon's own priority, for a machine where results arrive late. Read when the daemon starts. |";
    for (const rel of [
      "plugins/claude-code/skills/squeal/references/policy.md",
      "plugins/codex-runtime/skills/squeal/references/policy.md",
      "plugins/pi/skills/squeal/references/policy.md",
      "plugins/antigravity/skills/squeal/references/policy.md",
    ]) {
      expect(readFileSync(join(REPO, rel), "utf8")).toContain(expectedRow);
    }
  });
});
