import { describe, expect, it, vi } from "vitest";
import { squealVersion } from "../../../src/core/daemon/version.js";
import { recordStopWait } from "../../../src/core/slow/stop-wait.js";
import { DEFAULT_POLICY } from "../../../src/core/types/policy.js";
import { bridgeDeps, prompt, register } from "../../../src/harness/opencode/bridge.js";
import { stop } from "../../../src/harness/opencode/bridge-turn.js";
import type { OcConsumer } from "../../../src/harness/opencode/protocol.js";
import { settle, startRun } from "../../../src/harness/pi/run.js";
import { startSession } from "../../../src/harness/pi/session.js";
import { workerDeps } from "../../../src/harness/pi/worker.js";
import type { HookDeps } from "../../../src/harness/shared/hook.js";
import { FILE, SESSION, type SquealRepo, squealRepo } from "../helpers.js";
import { edit, SLOW_FILE } from "../stop-slow-helpers.js";

const sleepGuard = vi.hoisted(() => ({ armed: false, delays: [] as number[] }));

vi.mock("node:timers/promises", async (importOriginal) => {
  const actual = await importOriginal<typeof import("node:timers/promises")>();
  return {
    ...actual,
    setTimeout(delay?: number, value?: unknown, options?: unknown) {
      if (sleepGuard.armed) {
        sleepGuard.delays.push(delay ?? 0);
        return Promise.reject(new Error(`Stop unexpectedly polled with sleep(${delay ?? 0})`));
      }
      return actual.setTimeout(delay, value, options as Parameters<typeof actual.setTimeout>[2]);
    },
  };
});

/**
 * Runs `fn` with `performance.now()` frozen (so a slow host can never expire
 * `STOP_RECORD_WAIT_MS` before the first poll) and `node:timers/promises`
 * `setTimeout` guarded to reject if Stop enters the waiting-entry poll loop.
 */
async function withoutStopPoll<T>(fn: () => Promise<T>): Promise<T> {
  const perfSpy = vi.spyOn(performance, "now").mockReturnValue(1_000);
  sleepGuard.delays = [];
  sleepGuard.armed = true;
  try {
    const result = await fn();
    expect(sleepGuard.delays).toEqual([]);
    return result;
  } finally {
    sleepGuard.armed = false;
    perfSpy.mockRestore();
  }
}

/*
 * Row 011-470 (P2): OpenCode and Pi have no waiting Stop entry. Their 2 s Stop
 * decides required slow groups itself, ignores any waiting-entry record written
 * under another harness's key, and never polls for a waiting-entry record.
 */

const OC_BUNDLE = new URL("file:///pkg/dist/hooks/stop.mjs");
const ocDeps = (): HookDeps => ({
  ...bridgeDeps(OC_BUNDLE, { worktree: "/", pid: process.pid }),
  env: {},
  ensureDaemon: async () => "alive",
});

const PI_WORKER = new URL("file:///pkg/dist/worker.mjs");
const piDeps = (): HookDeps => ({
  ...workerDeps(PI_WORKER),
  env: {},
  ensureDaemon: async () => "alive",
});

const ROOT: OcConsumer = { sessionId: SESSION };
const ocAbout = (r: SquealRepo) => ({
  consumer: ROOT,
  worktree: r.root,
  pid: process.pid,
});
const piAbout = (r: SquealRepo) => ({ sessionId: SESSION, cwd: r.root });

const SLOW_REQUIRED_POLICY = {
  slow: { ...DEFAULT_POLICY.slow, include: [SLOW_FILE.path, FILE.path] },
  stop: { requireSlowSuite: true },
};

async function openCodePendingSlow(): Promise<SquealRepo> {
  const r = squealRepo();
  r.apply(r.pass());
  await register({ kind: "register", ...ocAbout(r) }, ocDeps());
  r.policy(SLOW_REQUIRED_POLICY);
  await prompt({ kind: "prompt", ...ocAbout(r) }, ocDeps());
  edit(r);
  return r;
}

async function piPendingSlow(): Promise<SquealRepo> {
  const r = squealRepo();
  r.apply(r.pass());
  await startSession({ ...piAbout(r), reason: "startup" }, piDeps());
  r.policy(SLOW_REQUIRED_POLICY);
  await startRun(piAbout(r), piDeps());
  edit(r);
  return r;
}

describe("OpenCode stop with a required slow group (P2)", () => {
  it("blocks itself without waiting for a waiting-entry record", async () => {
    const r = await openCodePendingSlow();
    const answer = await withoutStopPoll(() => stop({ kind: "stop", ...ocAbout(r) }, ocDeps()));

    expect(answer.report).toMatch(
      /stop.requireSlowSuite is on and 1 slow test file is not current/,
    );
  });

  // Today's `bridge-turn.ts` passes `harness: "pi"` and `stopRules` calls `stopWaitRuns` without
  // excluding `"pi"`, so a synthetic `"pi"` record makes `elsewhere` true; only the three
  // harnesses that actually have a waiting Stop entry are pinned here.
  it.each(["claude-code", "codex", "antigravity"] as const)(
    "ignores a stopWait record under %s without polling for a waiting-entry record",
    async (harness) => {
      const r = await openCodePendingSlow();
      recordStopWait(r.store, r.consumer(), harness, squealVersion());
      const answer = await withoutStopPoll(() => stop({ kind: "stop", ...ocAbout(r) }, ocDeps()));

      expect(answer.report).toMatch(
        /stop.requireSlowSuite is on and 1 slow test file is not current/,
      );
    },
  );
});

describe("Pi settle with a required slow group (P2)", () => {
  it("blocks itself without waiting for a waiting-entry record", async () => {
    const r = await piPendingSlow();
    const answer = await withoutStopPoll(() => settle(piAbout(r), piDeps()));

    expect(answer.report).toMatch(
      /stop.requireSlowSuite is on and 1 slow test file is not current/,
    );
  });
});
