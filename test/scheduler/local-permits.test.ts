import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createPermitPool, type PoolLease, poolPermitFile } from "../../src/core/capacity/pool.js";
import { TierCapacity, WAIT_FOR_CAPACITY } from "../../src/core/scheduler/capacity.js";
import { TierPermits } from "../../src/core/scheduler/local-permits.js";
import { PoolWaits, runWaitKey } from "../../src/core/scheduler/pool-wait.js";
import { takePermit } from "../../src/core/slow/slot.js";
import type { PoolWait } from "../../src/core/types/standing.js";

const gateObserver = vi.hoisted(() => ({
  onGate: null as ((worktreeId: string) => void) | null,
}));

vi.mock("../../src/core/capacity/pool.js", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../src/core/capacity/pool.js")>();
  return {
    ...actual,
    createPermitPool: (options: Parameters<typeof actual.createPermitPool>[0]) => {
      const pool = actual.createPermitPool(options);
      const readGate = pool.gate.bind(pool);
      pool.gate = () => {
        gateObserver.onGate?.(options.owner.worktreeId);
        return readGate();
      };
      return pool;
    },
  };
});

/*
 * Spec 021 D18, last bullet (row 021-21; the coordinator, request
 * 66d23a73): a background tier's run on another machine gives its local
 * permits back; one that comes back to run here waits for them again as a
 * backlog tier waits, and a cancel ends that wait with nothing taken.
 */

let root: string;
let dir: string;
const closing: { close(): void }[] = [];

beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), "squeal-local-permits-"));
  dir = join(root, "squeal-uid");
  mkdirSync(dir, { recursive: true, mode: 0o700 });
});

afterEach(() => {
  gateObserver.onGate = null;
  for (const item of closing.splice(0)) item.close();
  rmSync(root, { recursive: true, force: true });
});

/** A daemon's capacity over the pool of 4 permits, and its tier's grant of all 4. */
function tier(): { capacity: TierCapacity; lease: PoolLease } {
  // 64 CPUs on any machine: the ceiling, 48, stays above the slots, so they bind (row 011-404).
  const capacity = new TierCapacity(
    { dir, hostSlots: 4, host: null, cpus: 64 },
    "daemon",
    () => {},
  );
  closing.push(capacity);
  const lease = capacity.take(4, "fast", 1, "backlog");
  if (lease === null || lease === WAIT_FOR_CAPACITY) throw new Error("no grant");
  return { capacity, lease };
}

/** Another process that takes every free permit, without a CPU gate. */
function holder(): { take(): number; release(): void } {
  const pool = createPermitPool({
    dir,
    owner: { pid: process.pid, worktreeId: "holder" },
    hostSlots: 4,
    cores: null,
  });
  closing.push(pool);
  let lease: PoolLease | null = null;
  return {
    take: () => {
      lease = pool.acquire(4, "fast", 1, "checkpoint");
      return lease?.grant ?? 0;
    },
    release: () => lease?.release(),
  };
}

describe("a background tier's local permits (spec 021 D18, row 021-21)", () => {
  it("row 021-46: permits started away hold none, wait for the width they would ask, and give back what they took", async () => {
    const capacity = new TierCapacity(
      { dir, hostSlots: 4, host: null, cpus: 64 },
      "daemon",
      () => {},
    );
    closing.push(capacity);
    const permits = TierPermits.away(capacity, 3, 1, 10, runWaitKey("r-away"));
    expect(permits.lease).toBeNull();
    expect(locked()).toBe(0);
    // Away again changes nothing: there is nothing to give back.
    permits.away();
    const other = holder();
    expect(other.take()).toBe(4);
    let workers: number | null | undefined;
    void permits.back().then((granted) => {
      workers = granted;
    });
    await sleep(100);
    expect(workers).toBeUndefined();
    other.release();
    await until(() => workers !== undefined);
    expect(workers).toBe(3);
    expect(locked()).toBe(3);
    permits.release();
    expect(locked()).toBe(0);
  });

  it("gives them back, and takes them again once free, waiting while none is", async () => {
    const { capacity, lease } = tier();
    const permits = new TierPermits(capacity, lease, 1, 10);
    // Not given back: its grant, at once.
    expect(await permits.back()).toBe(4);
    expect(permits.lease).toBe(lease);
    permits.away();
    expect(permits.lease).toBeNull();
    const other = holder();
    expect(other.take()).toBe(4);
    let workers: number | null | undefined;
    void permits.back().then((granted) => {
      workers = granted;
    });
    await sleep(100);
    expect(workers).toBeUndefined();
    other.release();
    await until(() => workers !== undefined);
    expect(workers).toBeGreaterThanOrEqual(1);
    expect(workers).toBeLessThanOrEqual(4);
    expect(permits.lease?.grant).toBe(workers);
    // The run ended: what it took again goes back.
    permits.release();
    expect(locked()).toBe(0);
  });

  it("ends the wait on a cancel with nothing taken", async () => {
    const { capacity, lease } = tier();
    const permits = new TierPermits(capacity, lease, 1, 60_000);
    permits.away();
    const other = holder();
    expect(other.take()).toBe(4);
    const cancel = new AbortController();
    const waiting = permits.back(cancel.signal);
    await sleep(20);
    const at = Date.now();
    cancel.abort();
    expect(await waiting).toBeNull();
    expect(Date.now() - at).toBeLessThan(1_000);
    expect(permits.lease).toBeNull();
    other.release();
    // Nothing is held; the cancelled look stays a waiter's until it is forgotten (30 s).
    expect(locked()).toBe(0);
  });

  it("leaves the tier's own grant to the tier's end", () => {
    const { capacity, lease } = tier();
    const permits = new TierPermits(capacity, lease, 1);
    permits.release();
    expect(locked()).toBe(4);
    lease.release();
    expect(locked()).toBe(0);
  });

  it("runs at the grant it gave back when the pool fails, as a tier runs ungranted", async () => {
    const failing = { take: () => null } as unknown as TierCapacity;
    const lease: PoolLease = { grant: 3, permits: 3, shrinkTo() {}, release() {} };
    const permits = new TierPermits(failing, lease, 1, 10);
    permits.away();
    expect(await permits.back()).toBe(3);
  });
});

/** A recording stand-in for `TierCapacity` that logs every method called on it. */
function recordingCapacity(answers: readonly (PoolLease | typeof WAIT_FOR_CAPACITY | null)[]) {
  const calls: string[] = [];
  let index = 0;
  const capacity = {
    take(want: number, lane: string, least: number, kind: string) {
      calls.push(`take(${want},${lane},${least},${kind})`);
      return index < answers.length ? answers[index++] : WAIT_FOR_CAPACITY;
    },
    waitRefused(key: string) {
      calls.push(`waitRefused(${key})`);
    },
    waitEnded(key: string, granted: boolean) {
      calls.push(`waitEnded(${key},${granted})`);
    },
  } as unknown as TierCapacity;
  return { capacity, calls };
}

function fakeLease(grant: number): PoolLease {
  return { grant, permits: grant, shrinkTo() {}, release() {} };
}

/** A real `TierCapacity` and `PoolWaits` on a counted clock with one ordered event trace. */
function trackedTier(startNow = 1_000_000, startElapsed = 50_000) {
  const clock = {
    now: startNow,
    elapsed: startElapsed,
    steps: 0,
    nowCalls: 0,
    elapsedCalls: 0,
    stepCalls: 0,
  };
  const events: string[] = [];
  const lines: string[] = [];
  const rows: { lanes: Map<string, PoolWait>; at: number }[] = [];
  const waits = new PoolWaits({
    now: () => {
      clock.nowCalls++;
      events.push("now");
      return clock.now;
    },
    elapsed: () => {
      clock.elapsedCalls++;
      events.push("elapsed");
      return clock.elapsed;
    },
    steps: {
      get total() {
        clock.stepCalls++;
        events.push("steps");
        return clock.steps;
      },
    },
    log: (line) => {
      events.push("log");
      lines.push(line);
    },
    publish: (lanes, at) => {
      events.push("publish");
      rows.push({ lanes: new Map(lanes), at });
    },
  });
  gateObserver.onGate = (worktreeId) => {
    if (worktreeId === "daemon") events.push("gate");
  };
  const capacity = new TierCapacity(
    { dir, hostSlots: 4, host: null, cpus: 64 },
    "daemon",
    () => {},
    waits,
  );
  closing.push(capacity);
  const lease = capacity.take(4, "fast", 1, "backlog");
  if (lease === null || lease === WAIT_FOR_CAPACITY) throw new Error("no grant");
  return { capacity, lease, clock, events, lines, rows };
}

describe("a returning run's CPU wait moments (row 026-94)", () => {
  it("moment 1: makes no new call without a refusal (no away, immediate grant, failed pool, aborted signal)", async () => {
    const key = runWaitKey("run-1");

    // 1. `back` with no `away` before: no call at all.
    const noAway = recordingCapacity([]);
    const p1 = new TierPermits(noAway.capacity, fakeLease(3), 1, 10, key);
    expect(await p1.back()).toBe(3);
    expect(noAway.calls).toEqual([]);

    // 2. `back` whose first look is granted: only `take`.
    const immediate = recordingCapacity([fakeLease(2)]);
    const p2 = new TierPermits(immediate.capacity, fakeLease(3), 1, 10, key);
    p2.away();
    expect(await p2.back()).toBe(2);
    expect(immediate.calls).toEqual(["take(3,fast,1,backlog)"]);

    // 3. `back` whose first look answers `null` (failed pool): only `take`.
    const failed = recordingCapacity([null]);
    const p3 = new TierPermits(failed.capacity, fakeLease(3), 1, 10, key);
    p3.away();
    expect(await p3.back()).toBe(3);
    expect(failed.calls).toEqual(["take(3,fast,1,backlog)"]);

    // 4. `back` whose signal is already aborted: no call at all.
    const aborted = recordingCapacity([WAIT_FOR_CAPACITY]);
    const p4 = new TierPermits(aborted.capacity, fakeLease(3), 1, 10, key);
    p4.away();
    const cancel = new AbortController();
    cancel.abort();
    expect(await p4.back(cancel.signal)).toBeNull();
    expect(aborted.calls).toEqual([]);
  });

  it("moment 2: a refused look tells the wait before the sleep with no await between, and records since at that look", async () => {
    const key = runWaitKey("run-2");
    const rec = recordingCapacity([WAIT_FOR_CAPACITY, WAIT_FOR_CAPACITY, fakeLease(2)]);
    const permits = new TierPermits(rec.capacity, fakeLease(3), 1, 1, key);
    permits.away();
    const pending = permits.back();
    // Synchronously, before the first sleep resolves: `take` then `waitRefused`, no await between.
    expect(rec.calls).toEqual(["take(3,fast,1,backlog)", `waitRefused(${key})`]);
    expect(await pending).toBe(2);
    expect(rec.calls).toEqual([
      "take(3,fast,1,backlog)",
      `waitRefused(${key})`,
      "take(3,fast,1,backlog)",
      `waitRefused(${key})`,
      "take(3,fast,1,backlog)",
      `waitEnded(${key},true)`,
    ]);

    // Real TierCapacity and PoolWaits on a counted clock: `since` is the look's time, not construction or `away`.
    const { capacity, lease, clock, events, lines, rows } = trackedTier(1_000_000, 50_000);
    const runKey = runWaitKey("run-42");
    const real = new TierPermits(capacity, lease, 1, 60_000, runKey);
    expect(clock.nowCalls).toBe(0);
    expect(clock.elapsedCalls).toBe(0);
    expect(events).toEqual([]);

    clock.now = 1_005_000;
    clock.elapsed = 55_000;
    real.away();
    expect(clock.nowCalls).toBe(0);
    expect(clock.elapsedCalls).toBe(0);
    expect(events).toEqual([]);

    const other = holder();
    expect(other.take()).toBe(4);
    clock.now = 1_012_000;
    clock.elapsed = 62_000;
    const cancel = new AbortController();
    const waiting = real.back(cancel.signal);
    // Still synchronous after the first refused look: gate, then now, elapsed, log, publish, steps.
    expect(clock.nowCalls).toBe(1);
    expect(clock.elapsedCalls).toBe(1);
    expect(events).toEqual(["gate", "now", "elapsed", "log", "publish", "steps"]);
    expect(rows).toHaveLength(1);
    expect([...(rows[0]?.lanes.keys() ?? [])]).toEqual([runKey]);
    expect(rows[0]?.lanes.get(runKey)).toEqual({
      since: 1_012_000,
      busyCores: 4,
      cpus: 64,
      hostSlots: 4,
      grants: 4,
    });
    expect(lines).toEqual([
      "the pool refused run run-42, back from the remote: it waits for CPU (4 of 64 cores in use; Squeal's daemons hold 4 of 4 test slots); the daemon asks again every 2 s",
    ]);

    cancel.abort();
    await waiting;
    other.release();
  });

  it("moment 3: a grant after a refusal logs one line, writes once and drops the entry", async () => {
    const { capacity, lease, clock, events, lines, rows } = trackedTier(1_010_000, 10_000);
    const runKey = runWaitKey("run-grant");
    const permits = new TierPermits(capacity, lease, 1, 20, runKey);
    permits.away();
    const other = holder();
    expect(other.take()).toBe(4);

    const waiting = permits.back();
    expect(rows).toHaveLength(1);
    expect(lines).toHaveLength(1);
    expect(clock.nowCalls).toBe(1);
    expect(clock.elapsedCalls).toBe(1);
    expect(events).toEqual(["gate", "now", "elapsed", "log", "publish", "steps"]);

    // Advance within waiter freshness (< 30 s) and release atomically before the next look.
    clock.now += 5_000;
    clock.elapsed += 5_000;
    other.release();
    const granted = await waiting;
    expect(granted).toBeGreaterThanOrEqual(1);
    permits.release();

    expect(clock.nowCalls).toBe(2);
    expect(clock.elapsedCalls).toBe(2);
    expect(events).toEqual([
      "gate",
      "now",
      "elapsed",
      "log",
      "publish",
      "steps",
      "now",
      "elapsed",
      "log",
      "publish",
      "steps",
    ]);
    expect(lines).toEqual([
      "the pool refused run run-grant, back from the remote: it waits for CPU (4 of 64 cores in use; Squeal's daemons hold 4 of 4 test slots); the daemon asks again every 2 s",
      "the pool granted run run-grant, back from the remote, after 5 s of waiting for CPU",
    ]);
    expect(rows).toHaveLength(2);
    expect([...(rows[0]?.lanes.keys() ?? [])]).toEqual([runKey]);
    expect(rows[1]?.lanes.size).toBe(0);
  });

  it("moment 4: a cancel or a failed pool after a refusal logs stopped waiting, writes once and answers null or want", async () => {
    // Case A: cancel after a refusal -> null.
    const a = trackedTier(1_010_000, 10_000);
    const keyA = runWaitKey("run-cancel");
    const permitsA = new TierPermits(a.capacity, a.lease, 1, 60_000, keyA);
    permitsA.away();
    const otherA = holder();
    expect(otherA.take()).toBe(4);
    const cancel = new AbortController();
    const waitingA = permitsA.back(cancel.signal);
    expect(a.rows).toHaveLength(1);
    expect(a.events).toEqual(["gate", "now", "elapsed", "log", "publish", "steps"]);
    a.clock.now += 7_000;
    a.clock.elapsed += 7_000;
    cancel.abort();
    expect(await waitingA).toBeNull();
    otherA.release();
    expect(a.clock.nowCalls).toBe(2);
    expect(a.clock.elapsedCalls).toBe(2);
    expect(a.events).toEqual([
      "gate",
      "now",
      "elapsed",
      "log",
      "publish",
      "steps",
      "now",
      "elapsed",
      "log",
      "publish",
      "steps",
    ]);
    expect(a.lines).toEqual([
      "the pool refused run run-cancel, back from the remote: it waits for CPU (4 of 64 cores in use; Squeal's daemons hold 4 of 4 test slots); the daemon asks again every 2 s",
      "run run-cancel, back from the remote, stopped waiting for CPU after 7 s with no grant",
    ]);
    expect(a.rows).toHaveLength(2);
    expect(a.rows[1]?.lanes.size).toBe(0);

    // Case B: failed pool after a refusal -> the grant it gave back (4).
    const b = trackedTier(2_010_000, 20_000);
    const keyB = runWaitKey("run-fail");
    let failNext = false;
    const wrapped = {
      take: (...args: Parameters<TierCapacity["take"]>) =>
        failNext ? null : b.capacity.take(...args),
      waitRefused: (k: string) => b.capacity.waitRefused(k),
      waitEnded: (k: string, granted: boolean) => b.capacity.waitEnded(k, granted),
    } as unknown as TierCapacity;
    const permitsB = new TierPermits(wrapped, b.lease, 1, 20, keyB);
    permitsB.away();
    const otherB = holder();
    expect(otherB.take()).toBe(4);
    const waitingB = permitsB.back();
    expect(b.rows).toHaveLength(1);
    expect(b.events).toEqual(["gate", "now", "elapsed", "log", "publish", "steps"]);
    b.clock.now += 9_000;
    b.clock.elapsed += 9_000;
    failNext = true;
    expect(await waitingB).toBe(4);
    otherB.release();
    expect(b.clock.nowCalls).toBe(2);
    expect(b.clock.elapsedCalls).toBe(2);
    expect(b.events).toEqual([
      "gate",
      "now",
      "elapsed",
      "log",
      "publish",
      "steps",
      "now",
      "elapsed",
      "log",
      "publish",
      "steps",
    ]);
    expect(b.lines).toEqual([
      "the pool refused run run-fail, back from the remote: it waits for CPU (4 of 64 cores in use; Squeal's daemons hold 4 of 4 test slots); the daemon asks again every 2 s",
      "run run-fail, back from the remote, stopped waiting for CPU after 9 s with no grant",
    ]);
    expect(b.rows).toHaveLength(2);
    expect(b.rows[1]?.lanes.size).toBe(0);
  });
});

/** How many of the 4 permit files a holder locks now. */
function locked(): number {
  let count = 0;
  for (let i = 0; i < 4; i++) {
    const db = takePermit(join(dir, poolPermitFile(i)), {
      pid: process.pid,
      worktreeId: "counter",
    });
    if (db === null) count++;
    else db.close();
  }
  return count;
}

async function until(done: () => boolean, ms = 10_000): Promise<void> {
  const end = Date.now() + ms;
  while (!done()) {
    if (Date.now() > end) throw new Error("until: not met");
    await sleep(10);
  }
}
