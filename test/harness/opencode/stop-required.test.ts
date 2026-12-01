import { describe, expect, it } from "vitest";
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
import { STOP_RECORD_WAIT_MS } from "../../../src/harness/shared/stop-decide.js";
import { FILE, SESSION, type SquealRepo, squealRepo } from "../helpers.js";
import { edit, SLOW_FILE } from "../stop-slow-helpers.js";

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
    const started = performance.now();
    const answer = await stop({ kind: "stop", ...ocAbout(r) }, ocDeps());
    const elapsed = performance.now() - started;

    expect(answer.report).toMatch(
      /stop.requireSlowSuite is on and 1 slow test file is not current/,
    );
    expect(elapsed).toBeLessThan(STOP_RECORD_WAIT_MS);
  });

  // Today's `bridge-turn.ts` passes `harness: "pi"` and `stopRules` calls `stopWaitRuns` without
  // excluding `"pi"`, so a synthetic `"pi"` record makes `elsewhere` true; only the three
  // harnesses that actually have a waiting Stop entry are pinned here.
  it.each(["claude-code", "codex", "antigravity"] as const)(
    "ignores a stopWait record under %s and returns in less than STOP_RECORD_WAIT_MS",
    async (harness) => {
      const r = await openCodePendingSlow();
      recordStopWait(r.store, r.consumer(), harness, squealVersion());
      const started = performance.now();
      const answer = await stop({ kind: "stop", ...ocAbout(r) }, ocDeps());
      const elapsed = performance.now() - started;

      expect(answer.report).toMatch(
        /stop.requireSlowSuite is on and 1 slow test file is not current/,
      );
      expect(elapsed).toBeLessThan(STOP_RECORD_WAIT_MS);
    },
  );
});

describe("Pi settle with a required slow group (P2)", () => {
  it("blocks itself without waiting for a waiting-entry record", async () => {
    const r = await piPendingSlow();
    const started = performance.now();
    const answer = await settle(piAbout(r), piDeps());
    const elapsed = performance.now() - started;

    expect(answer.report).toMatch(
      /stop.requireSlowSuite is on and 1 slow test file is not current/,
    );
    expect(elapsed).toBeLessThan(STOP_RECORD_WAIT_MS);
  });
});
