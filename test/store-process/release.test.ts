import { existsSync } from "node:fs";
import { afterEach, describe, expect, it } from "vitest";
import { acquireDaemonLock } from "../../src/core/daemon/lock.js";
import {
  storeProcessLockPath,
  storeProcessSocketPath,
} from "../../src/core/store-process/paths.js";
import { release, type StartedStoreProcess } from "../../src/core/store-process/release.js";
import {
  type RunningStoreProcess,
  STORE_PROCESS_GRACE_MS,
  startStoreProcess,
} from "../../src/core/store-process/server.js";
import type { AbsolutePath, WorktreeId } from "../../src/core/types/common.js";
import { type Clone, clone, gatedWriter } from "./helpers.js";

/*
 * Spec 021 D22.2, review of the rebuild B1: a daemon stopped on purpose
 * while its store process still starts (lock held, no socket yet) tells
 * it once it serves, so that process stops instead of waiting its grace.
 * Row 021-47: one stopped tells the process it started, which stops unless
 * a client holds a lease; review of 0.1.797 B1: that process decides it, so
 * a lease another daemon took meanwhile keeps it serving.
 */

/** A store process the relay started, as its parent sees it; `leaves` counts the `leave` calls. */
function startedFake(running: boolean): StartedStoreProcess & { leaves: number } {
  return {
    leaves: 0,
    running: () => running,
    leave() {
      this.leaves++;
    },
  };
}

const clones: Clone[] = [];
afterEach(async () => {
  for (const at of clones.splice(0)) await at.cleanup();
});

describe("a leaving relay's release", { timeout: 30_000 }, () => {
  it.each([
    ["serving already", false],
    ["still starting", true],
  ])("stops a store process %s, its last client gone", async (_name, starting) => {
    const at = clone();
    clones.push(at);
    const writer = gatedWriter(at.commonDir);
    const started = startStoreProcess({
      commonDir: at.commonDir as AbsolutePath,
      log: () => {},
      writer: { script: writer.script },
      env: at.env,
      graceMs: STORE_PROCESS_GRACE_MS,
      checkMs: 60_000,
    });
    at.later(async () => {
      writer.open();
      const end = await started;
      if (typeof end !== "string") await end.stop();
    });
    const socketPath = storeProcessSocketPath(at.commonDir as AbsolutePath, "code", at.env);
    let running: RunningStoreProcess | null = null;
    if (!starting) {
      writer.open();
      running = (await started) as RunningStoreProcess;
    }
    expect(acquireDaemonLock(storeProcessLockPath(at.commonDir, "code"))).toBeNull();
    expect(existsSync(socketPath)).toBe(!starting);

    const target = {
      commonDir: at.commonDir as AbsolutePath,
      worktreeId: "w1" as WorktreeId,
      socketPath,
    };
    // Started by this relay or another: one that serves hears the release.
    const mine = startedFake(true);
    const released = release(target, null, true, starting ? {} : { started: mine });
    if (starting) {
      setTimeout(writer.open, 100);
      running = (await started) as RunningStoreProcess;
    }
    await released;
    expect(typeof running).toBe("object");
    const ended = await Promise.race([
      running?.ended,
      new Promise((resolve) => setTimeout(resolve, 5_000, "still serving")),
    ]);
    expect(ended).toBe("stopped");
    expect(mine.leaves).toBe(starting ? 0 : 1);
  });

  it("tells the store process it started that has not taken its lock yet (row 021-47)", async () => {
    const at = clone();
    clones.push(at);
    const target = {
      commonDir: at.commonDir as AbsolutePath,
      worktreeId: "w1" as WorktreeId,
      socketPath: storeProcessSocketPath(at.commonDir as AbsolutePath, "code", at.env),
    };
    const started = startedFake(true);
    const begun = performance.now();
    await release(target, null, true, { started });
    expect(started.leaves).toBe(1);
    expect(performance.now() - begun).toBeLessThan(1_000);
    // Not on a stop that is not on purpose: that daemon may come back within the grace.
    await release(target, null, false, { started });
    expect(started.leaves).toBe(1);
  });

  it("leaves a store process it started that already exited", async () => {
    const at = clone();
    clones.push(at);
    const target = {
      commonDir: at.commonDir as AbsolutePath,
      worktreeId: "w1" as WorktreeId,
      socketPath: storeProcessSocketPath(at.commonDir as AbsolutePath, "code", at.env),
    };
    const started = startedFake(false);
    await release(target, null, true, { started });
    expect(started.leaves).toBe(0);
  });

  it("returns at once when no store process holds the lock", async () => {
    const at = clone();
    clones.push(at);
    const target = {
      commonDir: at.commonDir as AbsolutePath,
      worktreeId: "w1" as WorktreeId,
      socketPath: storeProcessSocketPath(at.commonDir as AbsolutePath, "code", at.env),
    };
    const begun = performance.now();
    await release(target, null, true);
    expect(performance.now() - begun).toBeLessThan(1_000);
  });
});

/** Ended, or "still serving" after `ms`. */
function endedWithin(running: RunningStoreProcess, ms: number): Promise<unknown> {
  return Promise.race([
    running.ended,
    new Promise((resolve) => setTimeout(resolve, ms, "still serving")),
  ]);
}

// With another daemon's lease it serves on: `relay-leaving.test.ts`, through the CLI's signal.
describe("a store process its starter leaves (row 021-47, review of 0.1.797 B1)", {
  timeout: 30_000,
}, () => {
  /** A store process that serves at once, ended at the test's end. */
  const serving = async (at: Clone): Promise<RunningStoreProcess> => {
    const writer = gatedWriter(at.commonDir);
    writer.open();
    const started = await startStoreProcess({
      commonDir: at.commonDir as AbsolutePath,
      log: () => {},
      writer: { script: writer.script },
      env: at.env,
      graceMs: STORE_PROCESS_GRACE_MS,
      checkMs: 60_000,
    });
    if (typeof started === "string") throw new Error(`no store process: ${started}`);
    at.later(() => started.stop());
    return started;
  };

  it("stops at once when no client holds a lease", async () => {
    const at = clone();
    clones.push(at);
    const running = await serving(at);
    running.leave();
    expect(await endedWithin(running, 5_000)).toBe("stopped");
  });
});
