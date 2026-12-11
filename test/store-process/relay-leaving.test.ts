import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { acquireDaemonLock } from "../../src/core/daemon/lock.js";
import { storeProcessLockPath } from "../../src/core/store-process/paths.js";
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
 */

const clones: Clone[] = [];
afterEach(async () => {
  for (const at of clones.splice(0)) await at.cleanup();
});

/**
 * A preload that writes the process's pid to `$SQ_HELD/pid`, then waits
 * until `$SQ_HELD/go` exists: no signal handler of its own, no lock, no socket.
 */
const HOLD_BEFORE_START = `data:text/javascript,${encodeURIComponent(`
import fs from "node:fs";
const dir = process.env.SQ_HELD;
fs.writeFileSync(dir + "/pid", String(process.pid));
while (!fs.existsSync(dir + "/go")) Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 20);
`)}`;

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
      const pidFile = join(held, "pid");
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
      await until(() => existsSync(pidFile), 30_000);
      pid = Number(readFileSync(pidFile, "utf8"));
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
  },
);
