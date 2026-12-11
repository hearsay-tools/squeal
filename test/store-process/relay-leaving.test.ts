import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { acquireDaemonLock } from "../../src/core/daemon/lock.js";
import {
  storeProcessLockPath,
  storeProcessSocketPath,
} from "../../src/core/store-process/paths.js";
import { spawnStoreProcess } from "../../src/core/store-process/spawn.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import { type Clone, clone, LAUNCH, openThrough, relay, until } from "./helpers.js";

/*
 * Row 021-47 (spec 021 D22.2): a daemon starts its store process near the
 * end of its own start, and the process loads for most of a second before
 * it takes its lock. A daemon stopped on purpose inside that gap found the
 * lock free and no socket, said nothing, and the process then served with
 * no client for its whole five-minute grace: `test/daemon/composite-runner.test.ts`
 * left one past the end of CI runs, killed by `test/global-teardown.ts`.
 * Here the store process is held before its CLI loads, so the stop always
 * lands in that gap, whatever the runner's speed.
 *
 * Review of 0.1.797 B1: the leaving daemon only signals (SIGUSR2); the
 * store process itself stops unless a client holds a lease, so one that
 * served and was leased by another daemon before the signal came serves on.
 */

const clones: Clone[] = [];
afterEach(async () => {
  for (const at of clones.splice(0)) await at.cleanup();
});

/**
 * A preload that writes the process's pid to `$SQ_HELD/pid-<pid>`, then waits
 * until `$SQ_HELD/go` or `$SQ_HELD/go-<pid>` exists: no signal handler of its
 * own, no lock, no socket.
 */
const HOLD_BEFORE_START = `data:text/javascript,${encodeURIComponent(`
import fs from "node:fs";
const dir = process.env.SQ_HELD;
fs.writeFileSync(dir + "/pid-" + process.pid, "");
while (!fs.existsSync(dir + "/go") && !fs.existsSync(dir + "/go-" + process.pid)) Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 20);
`)}`;

/** The pids the held store processes wrote, in no order. */
function heldPids(held: string): number[] {
  return existsSync(held)
    ? readdirSync(held)
        .filter((name) => name.startsWith("pid-"))
        .map((name) => Number(name.slice(4)))
    : [];
}

/** Whether `pid` runs: not gone and not a zombie its parent has not reaped yet. */
function running(pid: number): boolean {
  try {
    return !/^\d+ \(.*\) Z /.test(readFileSync(`/proc/${pid}/stat`, "utf8"));
  } catch {
    return false;
  }
}

describe.runIf(process.platform === "linux")(
  "a daemon stopped while the store process it started still loads (row 021-47)",
  { timeout: 60_000 },
  () => {
    it("ends that process, which never served and so has no client", async () => {
      const at = clone();
      clones.push(at);
      const held = join(at.commonDir, "held");
      const launch = { ...LAUNCH, execArgv: [...LAUNCH.execArgv, "--import", HOLD_BEFORE_START] };
      const through = relay(at, "w1", { launch, env: { ...at.env, SQ_HELD: held } });
      mkdirSync(held);
      let pid = 0;
      at.later(() => {
        writeFileSync(join(held, "go"), "");
        if (pid !== 0 && running(pid)) process.kill(pid, "SIGKILL");
      });

      // The first write finds no store process: the relay starts one and writes this batch itself.
      const store = openThrough(at, through);
      store.meta.set("k", "1");
      await store.sent();
      expect(through.counts.direct).toBe(1);
      await until(() => heldPids(held).length > 0, 30_000);
      [pid = 0] = heldPids(held);
      expect(running(pid)).toBe(true);
      // Still before its lock: the gap the stop lands in.
      const lock = acquireDaemonLock(storeProcessLockPath(at.commonDir, "code"));
      expect(lock).not.toBeNull();
      lock?.release();

      await through.close(true);
      // Let it go on: had the stop left it, it would now take its lock and serve for its grace.
      writeFileSync(join(held, "go"), "");
      await until(() => !running(pid), 10_000);
    });

    // Review of 0.1.797 N1: a first one stalled past `startEveryMs` and a second one started.
    it("ends every one it started, not only the last", async () => {
      const at = clone();
      clones.push(at);
      const held = join(at.commonDir, "held");
      const launch = { ...LAUNCH, execArgv: [...LAUNCH.execArgv, "--import", HOLD_BEFORE_START] };
      const env = { ...at.env, SQ_HELD: held };
      const through = relay(at, "w1", { launch, env, timing: { hungMs: 1_000, startEveryMs: 0 } });
      mkdirSync(held);
      at.later(() => {
        writeFileSync(join(held, "go"), "");
        for (const pid of heldPids(held)) if (running(pid)) process.kill(pid, "SIGKILL");
      });

      // Each write finds no store process serving, so each starts one; both stay held.
      const store = openThrough(at, through);
      store.meta.set("k", "1");
      await store.sent();
      await until(() => heldPids(held).length === 1, 30_000);
      store.meta.set("k", "2");
      await store.sent();
      await until(() => heldPids(held).length === 2, 30_000);
      expect(through.counts.direct).toBe(2);
      const pids = heldPids(held);
      expect(pids.every(running)).toBe(true);

      await through.close(true);
      // Let them go on: one left would take the lock and serve for its grace.
      writeFileSync(join(held, "go"), "");
      await until(() => !pids.some(running), 10_000);
    });

    // Review of 0.1.797 round 2: the newer one served and was leased, the older one still loads.
    it("ends an older one still loading when it leaves with a lease on a newer one", async () => {
      const at = clone();
      clones.push(at);
      const held = join(at.commonDir, "held");
      const launch = { ...LAUNCH, execArgv: [...LAUNCH.execArgv, "--import", HOLD_BEFORE_START] };
      const env = { ...at.env, SQ_HELD: held };
      const through = relay(at, "w1", { launch, env, timing: { hungMs: 1_000, startEveryMs: 0 } });
      mkdirSync(held);
      at.later(() => {
        writeFileSync(join(held, "go"), "");
        for (const pid of heldPids(held)) if (running(pid)) process.kill(pid, "SIGKILL");
      });

      const store = openThrough(at, through);
      store.meta.set("k", "1");
      await store.sent();
      await until(() => heldPids(held).length === 1, 30_000);
      const [older = 0] = heldPids(held);
      store.meta.set("k", "2");
      await store.sent();
      await until(() => heldPids(held).length === 2, 30_000);
      const newer = heldPids(held).find((pid) => pid !== older) ?? 0;

      // Only the newer one goes on: it serves, and the next write leases it.
      writeFileSync(join(held, `go-${newer}`), "");
      const socket = storeProcessSocketPath(at.commonDir as AbsolutePath, "code", at.env);
      await until(() => existsSync(socket), 120_000);
      store.meta.set("k", "3");
      await store.sent();
      expect(through.counts.sent).toBe(1);

      await through.close(true);
      await until(() => !running(newer), 10_000);
      // Let the older one go on: told nothing, it would take the free lock and serve its grace.
      writeFileSync(join(held, "go"), "");
      await until(() => !running(older), 10_000);
    }, 240_000);

    it("serves on when another daemon leased it before the signal came", async () => {
      const at = clone();
      clones.push(at);
      const other = relay(at, "w2");
      const store = openThrough(at, other);
      // No store process yet: the first batch is written here, which makes the file.
      store.meta.set("k", "1");
      await store.sent();
      expect(other.counts.direct).toBe(1);

      const pid = spawnStoreProcess(at.commonDir as AbsolutePath, LAUNCH, at.env);
      expect(pid).not.toBeNull();
      at.later(() => {
        if (pid !== null && running(pid)) process.kill(pid, "SIGKILL");
      });
      const socket = storeProcessSocketPath(at.commonDir as AbsolutePath, "code", at.env);
      // The whole CLI loads from the sources: on a slow runner that takes long (CI, Node 22).
      await until(() => existsSync(socket), 120_000);
      store.meta.set("k", "2");
      await store.sent();
      expect(other.counts.sent).toBe(1);

      // Its starter leaves now: the lease the other daemon holds keeps it serving.
      process.kill(pid as number, "SIGUSR2");
      await new Promise((resolve) => setTimeout(resolve, 500));
      store.meta.set("k", "3");
      await store.sent();
      expect(other.counts.sent).toBe(2);
      expect(running(pid as number)).toBe(true);

      // The other daemon leaves too: no client left, so it stops without its grace.
      await other.close(true);
      await until(() => !running(pid as number), 10_000);
    }, 240_000);
  },
);
