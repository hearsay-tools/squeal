import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it, vi } from "vitest";
import {
  type GroupProcess,
  type ProcessExit,
  startGroup,
} from "../../../src/runners/process/group.js";
import { KILL_GRACE_MS, runProcessPool } from "../../../src/runners/process/pool.js";

const root = mkdtempSync(join(tmpdir(), "squeal-process-pool-"));
afterAll(() => rmSync(root, { recursive: true, force: true }));

let dirs = 0;
function caseDir(name: string): string {
  const dir = join(root, `${dirs++}-${name}`);
  mkdirSync(dir, { recursive: true });
  return dir;
}

/** Spawns a short-lived Node child through `startGroup` with logs in `dir`. */
function spawnNode(
  dir: string,
  tag: string,
  code: string,
  extraArgs: readonly string[] = [],
): GroupProcess {
  return startGroup({
    command: process.execPath,
    args: ["-e", code, ...extraArgs],
    cwd: dir,
    env: process.env,
    stdout: join(dir, `stdout-${tag}.log`),
    stderr: join(dir, `stderr-${tag}.log`),
  });
}

async function waitForFile(path: string): Promise<void> {
  for (let waited = 0; !existsSync(path); ) {
    if (waited > 15_000) throw new Error(`timed out waiting for ${path}`);
    await new Promise((r) => setTimeout(r, 15));
    waited += 15;
  }
}

/** Child script: writes `before\n`, installs a SIGTERM handler, signals `ready`, then waits. */
const TRAP_SCRIPT = `
const fs = require("node:fs");
const [ready, out, mode] = process.argv.slice(1);
fs.writeFileSync(out, "before\\n");
process.on("SIGTERM", () => {
  fs.appendFileSync(out, "after\\n");
  if (mode === "exit0") process.exit(0);
});
fs.writeFileSync(ready, "ready");
setInterval(() => {}, 10_000);
`;

describe("runProcessPool", () => {
  it("runs units up to concurrency with acquired slots and marks them unsignalled", async () => {
    const dir = caseDir("concurrency");
    const available = [0, 1];
    const waiters: Array<(slot: number | null) => void> = [];
    let held = 0;
    let peak = 0;
    const released: number[] = [];

    const slots = {
      acquire(signal: AbortSignal): Promise<number | null> {
        const next = available.shift();
        if (next !== undefined) {
          held += 1;
          peak = Math.max(peak, held);
          return Promise.resolve(next);
        }
        return new Promise((resolve) => {
          const onAbort = () => {
            const idx = waiters.indexOf(deliver);
            if (idx >= 0) waiters.splice(idx, 1);
            resolve(null);
          };
          const deliver = (slot: number | null) => {
            signal.removeEventListener("abort", onAbort);
            resolve(slot);
          };
          signal.addEventListener("abort", onAbort, { once: true });
          waiters.push(deliver);
        });
      },
      release(slot: number): void {
        held -= 1;
        released.push(slot);
        const waiter = waiters.shift();
        if (waiter !== undefined) {
          held += 1;
          peak = Math.max(peak, held);
          waiter(slot);
        } else {
          available.push(slot);
        }
      },
    };

    const usedSlots: Array<[string, number]> = [];
    const results: Array<{ unit: string; exit: ProcessExit; signalled: boolean }> = [];
    const outcome = await runProcessPool({
      units: ["a", "b", "c"],
      concurrency: 2,
      timeoutMs: 15_000,
      slots,
      start: (unit, slot) => {
        usedSlots.push([unit, slot]);
        return spawnNode(dir, unit, "setTimeout(() => process.exit(0), 60);");
      },
      ended: (unit, exit, signalled) => {
        results.push({ unit, exit, signalled });
      },
    });

    expect(outcome).toEqual({ expired: false, cancelled: false });
    expect(peak).toBe(2);
    expect(held).toBe(0);
    expect(released).toHaveLength(3);
    expect(usedSlots).toHaveLength(3);
    expect(results).toHaveLength(3);
    for (const r of results) {
      expect(r.signalled).toBe(false);
      expect(r.exit).toEqual({ code: 0, signal: null, error: null });
    }
  });

  it("enforces a deadline, calls beforeSignal before SIGTERM, and stamps signalled in the exit turn", async () => {
    const dir = caseDir("deadline");
    const ready = join(dir, "ready");
    const out = join(dir, "events.log");
    const order: string[] = [];
    let cutBytes: number | null = null;
    const started: string[] = [];
    const ended: Array<{ unit: string; exit: ProcessExit; signalled: boolean }> = [];

    const outcome = await runProcessPool({
      units: ["fast", "trapped", "queued"],
      concurrency: 1,
      timeoutMs: 1_500,
      start: (unit) => {
        started.push(unit);
        if (unit === "fast") return spawnNode(dir, unit, "process.exit(0);");
        const proc = spawnNode(dir, unit, TRAP_SCRIPT, [ready, out, "exit0"]);
        return {
          exited: proc.exited,
          kill: (sig) => {
            order.push(`kill:${unit}:${sig}`);
            proc.kill(sig);
          },
        };
      },
      beforeSignal: (unit) => {
        order.push(`beforeSignal:${unit}`);
        if (unit === "trapped" && existsSync(out)) cutBytes = statSync(out).size;
      },
      ended: (unit, exit, signalled) => {
        ended.push({ unit, exit, signalled });
      },
    });

    expect(outcome).toEqual({ expired: true, cancelled: false });
    expect(started).toEqual(["fast", "trapped"]);
    expect(order).toEqual(["beforeSignal:trapped", "kill:trapped:SIGTERM"]);
    // The child trapped SIGTERM and exited 0 after appending "after\n":
    // beforeSignal saw only "before\n", and signalled was stamped true despite exit code 0.
    expect(cutBytes).toBe(Buffer.byteLength("before\n"));
    expect(readFileSync(out, "utf8")).toBe("before\nafter\n");
    const fast = ended.find((e) => e.unit === "fast");
    const trapped = ended.find((e) => e.unit === "trapped");
    expect(fast).toEqual({
      unit: "fast",
      exit: { code: 0, signal: null, error: null },
      signalled: false,
    });
    expect(trapped).toEqual({
      unit: "trapped",
      exit: { code: 0, signal: null, error: null },
      signalled: true,
    });
  });

  it("escalates to SIGKILL after killGraceMs when a process ignores SIGTERM", async () => {
    const dir = caseDir("sigkill");
    const ready = join(dir, "ready");
    const out = join(dir, "events.log");
    const stop = new AbortController();
    const ended: Array<{ unit: string; exit: ProcessExit; signalled: boolean }> = [];

    const running = runProcessPool({
      units: ["stubborn"],
      timeoutMs: null,
      signal: stop.signal,
      killGraceMs: 150,
      start: (unit) => spawnNode(dir, unit, TRAP_SCRIPT, [ready, out, "ignore"]),
      ended: (unit, exit, signalled) => {
        ended.push({ unit, exit, signalled });
      },
    });

    await waitForFile(ready);
    stop.abort();
    const outcome = await running;

    expect(outcome).toEqual({ expired: false, cancelled: true });
    expect(ended).toEqual([
      {
        unit: "stubborn",
        exit: { code: null, signal: "SIGKILL", error: null },
        signalled: true,
      },
    ]);
    expect(KILL_GRACE_MS).toBe(2_000);
  });

  it("stops running units, aborts slot waits, and skips queued units on signal abort", async () => {
    const dir = caseDir("abort");
    const ready = join(dir, "ready");
    const out = join(dir, "events.log");
    const stop = new AbortController();
    let slotTaken = false;
    let waitAborted = false;
    let releases = 0;
    const started: string[] = [];
    const order: string[] = [];
    const ended: Array<{ unit: string; exit: ProcessExit; signalled: boolean }> = [];

    const running = runProcessPool({
      units: ["running", "waiting", "queued"],
      concurrency: 2,
      timeoutMs: 30_000,
      signal: stop.signal,
      slots: {
        acquire: (signal) => {
          if (!slotTaken) {
            slotTaken = true;
            return Promise.resolve("slot-0");
          }
          return new Promise((resolve) => {
            signal.addEventListener(
              "abort",
              () => {
                waitAborted = true;
                resolve(null);
              },
              { once: true },
            );
          });
        },
        release: () => {
          releases += 1;
        },
      },
      start: (unit) => {
        started.push(unit);
        const proc = spawnNode(dir, unit, TRAP_SCRIPT, [ready, out, "exit0"]);
        return {
          exited: proc.exited,
          kill: (sig) => {
            order.push(`kill:${unit}:${sig}`);
            proc.kill(sig);
          },
        };
      },
      beforeSignal: (unit) => {
        order.push(`beforeSignal:${unit}`);
      },
      ended: (unit, exit, signalled) => {
        ended.push({ unit, exit, signalled });
      },
    });

    await waitForFile(ready);
    stop.abort();
    const outcome = await running;

    expect(outcome).toEqual({ expired: false, cancelled: true });
    expect(waitAborted).toBe(true);
    expect(started).toEqual(["running"]);
    expect(releases).toBe(1);
    expect(order).toEqual(["beforeSignal:running", "kill:running:SIGTERM"]);
    expect(ended).toEqual([
      {
        unit: "running",
        exit: { code: 0, signal: null, error: null },
        signalled: true,
      },
    ]);
  });

  it("starts nothing when signal is already aborted", async () => {
    const started: string[] = [];
    let acquired = 0;
    const outcome = await runProcessPool({
      units: ["a", "b"],
      timeoutMs: 1_000,
      signal: AbortSignal.abort(),
      slots: {
        acquire: () => {
          acquired += 1;
          return Promise.resolve(0);
        },
        release: () => {},
      },
      start: (unit) => {
        started.push(unit);
        throw new Error("should not start");
      },
    });

    expect(outcome).toEqual({ expired: false, cancelled: true });
    expect(acquired).toBe(0);
    expect(started).toEqual([]);
  });

  it("clears all timers and releases its slot when start throws", async () => {
    const created = new Set<ReturnType<typeof setTimeout>>();
    const realSetTimeout = globalThis.setTimeout;
    const realClearTimeout = globalThis.clearTimeout;
    const setSpy = vi.spyOn(globalThis, "setTimeout").mockImplementation(((
      fn: (...args: unknown[]) => void,
      ms?: number,
      ...args: unknown[]
    ) => {
      const handle = realSetTimeout(fn, ms, ...args);
      created.add(handle);
      return handle;
    }) as typeof setTimeout);
    const clearSpy = vi.spyOn(globalThis, "clearTimeout").mockImplementation(((
      handle?: ReturnType<typeof setTimeout>,
    ) => {
      if (handle !== undefined) created.delete(handle);
      realClearTimeout(handle);
    }) as typeof clearTimeout);

    const order: string[] = [];
    try {
      await expect(
        runProcessPool({
          units: ["bad"],
          timeoutMs: 60_000,
          slots: {
            acquire: () => Promise.resolve("s1"),
            release: (slot) => {
              order.push(`release:${slot}`);
            },
          },
          start: () => {
            throw new Error("start boom");
          },
          cleanup: (unit) => {
            order.push(`cleanup:${unit}`);
          },
        }),
      ).rejects.toThrow("start boom");

      expect(order).toEqual(["cleanup:bad", "release:s1"]);
      expect(created.size).toBe(0);
    } finally {
      setSpy.mockRestore();
      clearSpy.mockRestore();
      for (const handle of created) realClearTimeout(handle);
    }
  });

  it("stops starting queued units once shouldContinue returns false", async () => {
    const dir = caseDir("continue");
    let keepGoing = true;
    const started: string[] = [];
    const outcome = await runProcessPool({
      units: ["first", "second"],
      concurrency: 1,
      timeoutMs: 10_000,
      shouldContinue: () => keepGoing,
      start: (unit) => {
        started.push(unit);
        return spawnNode(dir, unit, "process.exit(0);");
      },
      ended: () => {
        keepGoing = false;
      },
    });

    expect(outcome).toEqual({ expired: false, cancelled: false });
    expect(started).toEqual(["first"]);
  });
});
